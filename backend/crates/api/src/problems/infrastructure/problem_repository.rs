use domain::images::ImageKey;
use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::{
    CountedPosts, EarlierProblem, Editing, Posting, ProblemRepository, ProblemState,
    RemovedProblem, Removing, Revision,
};
use domain::problems::{
    CapsInForce, CategoryChoice, Hiding, ListedRemoval, NewTagCap, PostKind, Problem,
    RemovalRecord, Remover, StoredPosts, Tag, TagCapReached, TagRulings, Tags,
};
use domain::reports::ReportReason;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::queries::removed;

/// The **Problems** in Postgres, for the writes a use case makes. It reads `problems`
/// directly, not through `visible_problems!`, since a **Hidden** **Problem** is one it must
/// find, and one that counts when a **Member** posts the same Problem again.
pub struct PgProblemRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgProblemRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl ProblemRepository for PgProblemRepository<'_> {
    async fn state(&self, number: i64) -> Result<Option<ProblemState>, RepositoryError> {
        let row = sqlx::query!(
            "SELECT hidden_at, hidden_reason, hidden_note FROM problems WHERE number = $1",
            number,
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("read whether the Problem is Hidden"))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let hiding = stored_hiding(row.hidden_at, row.hidden_reason, row.hidden_note)
            .map_err(failed("read whether the Problem is Hidden"))?;
        Ok(Some(
            hiding.map_or(ProblemState::Shown, ProblemState::Hidden),
        ))
    }

    async fn hide(&self, number: i64, hiding: &Hiding) -> Result<bool, RepositoryError> {
        let hidden = sqlx::query!(
            "UPDATE problems SET hidden_at = $2, hidden_reason = $3, hidden_note = $4
             WHERE number = $1 AND hidden_at IS NULL",
            number,
            hiding.hidden_at(),
            hiding.reason().name(),
            hiding.note(),
        )
        .execute(self.pool)
        .await
        .map_err(failed("hide the Problem"))?;
        Ok(hidden.rows_affected() == 1)
    }

    async fn unhide(&self, number: i64) -> Result<bool, RepositoryError> {
        let shown = sqlx::query!(
            "UPDATE problems SET hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL
             WHERE number = $1 AND hidden_at IS NOT NULL",
            number,
        )
        .execute(self.pool)
        .await
        .map_err(failed("show the Problem again"))?;
        Ok(shown.rows_affected() == 1)
    }

    async fn category_slugs(&self) -> Result<Vec<String>, RepositoryError> {
        sqlx::query_scalar!("SELECT slug FROM categories ORDER BY position")
            .fetch_all(self.pool)
            .await
            .map_err(failed("read the Categories"))
    }

    async fn post(
        &self,
        problem: &Problem,
        categories: &CategoryChoice,
        tags: &Tags,
        posted_by: MemberId,
        caps: &CapsInForce,
        new_tags: &NewTagCap,
    ) -> Result<Posting, RepositoryError> {
        let post = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Member's row serialises their posts, so a second one waits here and
            // then sees the first, for the duplicate check and their caps alike; a Member
            // leaving the site waits too, then clears `posted_by` on what this stored. Other
            // Members' posts are not locked out, so the site-wide caps may overshoot by a few.
            if !lock_member(&mut transaction, posted_by).await? {
                return Ok(Posting::NoMember);
            }
            let earlier = earlier_post(
                &mut transaction,
                posted_by,
                problem.title(),
                problem.description(),
                None,
            )
            .await?;
            if let Some(earlier) = earlier {
                return Ok(Posting::AlreadyPosted(earlier));
            }
            let counted_after = caps.counted_after();
            let across_the_site = posted_after(&mut transaction, counted_after).await?;
            let by_the_member =
                posted_by_member_after(&mut transaction, posted_by, counted_after).await?;
            let stored = StoredPosts {
                across_the_site: &across_the_site,
                by_the_member: &by_the_member,
            };
            let fills_site_cap = match caps.judge(stored) {
                Ok(fills_site_cap) => fills_site_cap,
                Err(reached) => return Ok(Posting::CapReached(reached)),
            };
            // The Problem is not stored yet, so it carries no Tag to lock.
            let new = lock_tags(&mut transaction, problem.id(), tags).await?;
            if let Err(reached) = judge_new_tags(&mut transaction, posted_by, new_tags, new).await?
            {
                return Ok(Posting::TagCapReached(reached));
            }
            let number = insert_problem(&mut transaction, problem, posted_by).await?;
            file_under(&mut transaction, problem.id(), categories).await?;
            let created = tag_with(&mut transaction, problem.id(), tags).await?;
            log_tag_creations(&mut transaction, posted_by, problem.created_at(), created).await?;
            classify(&mut transaction, problem.id()).await?;
            transaction.commit().await?;
            Ok(Posting::Posted {
                number,
                fills_site_cap,
            })
        };
        post.await.map_err(failed("post the Problem"))
    }

    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            Ok(CountedPosts {
                across_the_site: posted_after(&mut connection, after).await?,
                by_the_member: posted_by_member_after(&mut connection, member_id, after).await?,
            })
        };
        read.await
            .map_err(failed("read when the Problems the caps count were posted"))
    }

    async fn remove(
        &self,
        number: i64,
        remover: Remover,
        removed_at: OffsetDateTime,
    ) -> Result<Removing, RepositoryError> {
        let remove = async {
            let mut transaction = self.pool.begin().await?;
            let poster = remover.poster();
            if let Some(member_id) = poster {
                // Locking the Member's row waits for a departure under way, as a post does,
                // so a Member who just left is answered as one, and not as someone else.
                if !lock_member(&mut transaction, member_id).await? {
                    return Ok(Removing::NoMember);
                }
                if removed_by(&mut transaction, number, member_id).await? {
                    return Ok(Removing::AlreadyRemoved);
                }
            }
            // Locking the Problem's row makes a Vote, a Report or a hide wait for the removal,
            // and a departure too, which clears `posted_by` before it deletes the Member's row,
            // so the record never names a Member who is gone. With a poster, only theirs.
            let problem = sqlx::query!(
                "SELECT id, created_at, posted_by, hidden_at, hidden_reason, hidden_note
                 FROM problems
                 WHERE number = $1 AND ($2::uuid IS NULL OR posted_by = $2)
                 FOR UPDATE",
                number,
                poster.map(|poster| poster.as_uuid()),
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(problem) = problem else {
                return Ok(Removing::NoProblem);
            };
            let hiding = stored_hiding(
                problem.hidden_at,
                problem.hidden_reason,
                problem.hidden_note,
            )?;
            let posted_by = problem.posted_by.map(MemberId::new);
            let record = RemovalRecord::new(
                PostKind::Problem,
                number,
                problem.created_at,
                posted_by,
                hiding.as_ref(),
                remover,
                removed_at,
            );
            let removed = erase(&mut transaction, problem.id, &record).await?;
            transaction.commit().await?;
            Ok(Removing::Removed(removed))
        };
        remove.await.map_err(failed("remove the Problem"))
    }

    async fn edit(
        &self,
        number: i64,
        edited_by: MemberId,
        revision: Option<Revision<'_>>,
        edited_at: OffsetDateTime,
        new_tags: &NewTagCap,
    ) -> Result<Editing, RepositoryError> {
        let edit = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Member's row serialises their edits with their posts, so two of them
            // at once cannot both make the same Problem twice; a Member who just left is
            // answered as one, and not as someone else.
            if !lock_member(&mut transaction, edited_by).await? {
                return Ok(Editing::NoMember);
            }
            // Locking the Problem's row makes a hide, a removal or another edit wait for this
            // one, so a Problem is never edited once it is Hidden, and two edits at once each
            // leave it within the limits. Someone else's is not locked: it is answered as no
            // Problem, whoever can see it.
            let problem = sqlx::query!(
                r#"SELECT id, title, description, place, hidden_at IS NOT NULL AS "hidden!"
                   FROM problems
                   WHERE number = $1 AND posted_by = $2
                   FOR UPDATE"#,
                number,
                edited_by.as_uuid(),
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(problem) = problem else {
                return Ok(Editing::NoProblem);
            };
            if problem.hidden {
                return Ok(Editing::Hidden);
            }
            let Some(revision) = revision else {
                return Ok(Editing::Refused);
            };
            let text = revision.text;
            let same_text = text.is_stored_as(
                &problem.title,
                &problem.description,
                problem.place.as_deref(),
            );
            if same_text && stored_as(&mut transaction, problem.id, &revision).await? {
                return Ok(Editing::Unchanged);
            }
            let duplicate = earlier_post(
                &mut transaction,
                edited_by,
                text.title(),
                text.description(),
                Some(number),
            )
            .await?;
            if let Some(duplicate) = duplicate {
                return Ok(Editing::Duplicate(duplicate.number));
            }
            let new = lock_tags(&mut transaction, problem.id, revision.tags).await?;
            if let Err(reached) = judge_new_tags(&mut transaction, edited_by, new_tags, new).await?
            {
                return Ok(Editing::TagCapReached(reached));
            }
            sqlx::query!(
                "UPDATE problems
                 SET title = $2, description = $3, place = $4, edited_at = $5, updated_at = $5
                 WHERE id = $1",
                problem.id,
                text.title(),
                text.description(),
                text.place(),
                edited_at,
            )
            .execute(&mut *transaction)
            .await?;
            let carried = unfile_and_untag(&mut transaction, problem.id).await?;
            file_under(&mut transaction, problem.id, revision.categories).await?;
            let created = tag_with(&mut transaction, problem.id, revision.tags).await?;
            log_tag_creations(&mut transaction, edited_by, edited_at, created).await?;
            classify(&mut transaction, problem.id).await?;
            delete_unused_tags(&mut transaction, &carried).await?;
            transaction.commit().await?;
            Ok(Editing::Edited)
        };
        edit.await.map_err(failed("edit the Problem"))
    }

    async fn forget_posters_before(
        &self,
        posted_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "UPDATE removed_posts SET posted_by = NULL
             WHERE kind = 'problem' AND posted_by IS NOT NULL AND posted_at < $1",
            posted_before,
        )
        .execute(self.pool)
        .await
        .map_err(failed("forget the posters of Removed Problems"))?;
        Ok(())
    }

    async fn tag_rulings(&self, typed: &[Tag]) -> Result<TagRulings, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            let folded: Vec<&str> = typed.iter().map(Tag::folded).collect();
            let merged = sqlx::query!(
                "SELECT folded, display FROM merged_tags WHERE folded = ANY($1::text[])",
                &folded as &[&str],
            )
            .fetch_all(&mut *connection)
            .await?
            .into_iter()
            .map(|row| Ok((row.folded, stored_tag(&row.display)?)))
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
            let named: Vec<&str> = folded
                .iter()
                .copied()
                .chain(merged.iter().map(|(_, target)| target.folded()))
                .collect();
            let refused = sqlx::query_scalar!(
                "SELECT folded FROM refused_tags WHERE folded = ANY($1::text[])",
                &named as &[&str],
            )
            .fetch_all(&mut *connection)
            .await?;
            Ok(TagRulings::new(refused, merged))
        };
        read.await
            .map_err(failed("read what maintainers decided about the Tags"))
    }

    async fn refuse_tag(&self, tag: &Tag) -> Result<u64, RepositoryError> {
        let refuse = async {
            let mut transaction = self.pool.begin().await?;
            lock_carriers(&mut transaction, &[tag]).await?;
            let carriers = carriers_of(&mut transaction, tag).await?;
            drop_tag(&mut transaction, tag).await?;
            sqlx::query!(
                "INSERT INTO refused_tags (folded) VALUES ($1) ON CONFLICT DO NOTHING",
                tag.folded(),
            )
            .execute(&mut *transaction)
            .await?;
            for problem_id in &carriers {
                classify(&mut transaction, *problem_id).await?;
            }
            transaction.commit().await?;
            Ok(u64::try_from(carriers.len()).unwrap_or(u64::MAX))
        };
        refuse.await.map_err(failed("refuse the Tag"))
    }

    async fn allow_tag(&self, tag: &Tag) -> Result<bool, RepositoryError> {
        sqlx::query!("DELETE FROM refused_tags WHERE folded = $1", tag.folded())
            .execute(self.pool)
            .await
            .map(|allowed| allowed.rows_affected() == 1)
            .map_err(failed("allow the Tag"))
    }

    async fn merge_tag(&self, from: &Tag, into: &Tag) -> Result<u64, RepositoryError> {
        let merge = async {
            let mut transaction = self.pool.begin().await?;
            lock_carriers(&mut transaction, &[from, into]).await?;
            let moved = carriers_of(&mut transaction, from).await?;
            let kept = carriers_of(&mut transaction, into).await?;
            if from == into || moved.is_empty() {
                // Nothing to carry over: the target keeps its row, if it has one, and takes
                // the display form given; a Tag no Problem carries gets no row.
                sqlx::query!(
                    "UPDATE tags SET display = $2 WHERE folded = $1",
                    into.folded(),
                    into.display(),
                )
                .execute(&mut *transaction)
                .await?;
            } else {
                let into_id = sqlx::query_scalar!(
                    "INSERT INTO tags (id, folded, display) VALUES ($1, $2, $3)
                     ON CONFLICT (folded) DO UPDATE SET display = EXCLUDED.display
                     RETURNING id",
                    Uuid::now_v7(),
                    into.folded(),
                    into.display(),
                )
                .fetch_one(&mut *transaction)
                .await?;
                sqlx::query!(
                    "INSERT INTO problem_tags (problem_id, tag_id) SELECT unnest($1::uuid[]), $2
                     ON CONFLICT DO NOTHING",
                    &moved,
                    into_id,
                )
                .execute(&mut *transaction)
                .await?;
            }
            if from != into {
                drop_tag(&mut transaction, from).await?;
            }
            remember_merge(&mut transaction, from, into).await?;
            // The Problems that already carried `into` read its display form, which may change.
            let mut touched: Vec<Uuid> = [moved.as_slice(), &kept].concat();
            touched.sort_unstable();
            touched.dedup();
            for problem_id in touched {
                classify(&mut transaction, problem_id).await?;
            }
            transaction.commit().await?;
            Ok(u64::try_from(moved.len()).unwrap_or(u64::MAX))
        };
        merge.await.map_err(failed("merge the Tag"))
    }

    async fn forget_tag_creations_before(
        &self,
        before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!("DELETE FROM tag_creations WHERE created_at <= $1", before)
            .execute(self.pool)
            .await
            .map(|_| ())
            .map_err(failed("forget the Tags created more than a day ago"))
    }

    async fn delete_tags_no_problem_carries(&self) -> Result<u64, RepositoryError> {
        let delete = async {
            let mut transaction = self.pool.begin().await?;
            let unused = sqlx::query_scalar!(
                "SELECT id FROM tags
                 WHERE NOT EXISTS (SELECT 1 FROM problem_tags WHERE tag_id = tags.id)"
            )
            .fetch_all(&mut *transaction)
            .await?;
            let deleted = delete_unused_tags(&mut transaction, &unused).await?;
            transaction.commit().await?;
            Ok(deleted)
        };
        delete
            .await
            .map_err(failed("delete the Tags no Problem carries"))
    }

    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError> {
        let remove = async {
            let mut transaction = self.pool.begin().await?;
            if removed(&mut *transaction, removal.number).await? {
                return Ok(false);
            }
            // Locking the Problem's row orders this with a removal, a Vote, a Report or a hide
            // under way, as a removal does.
            let problem = sqlx::query!(
                "SELECT id, created_at, posted_by, hidden_at, hidden_reason, hidden_note
                 FROM problems
                 WHERE number = $1
                 FOR UPDATE",
                removal.number,
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(problem) = problem else {
                return Ok(false);
            };
            let hiding = stored_hiding(
                problem.hidden_at,
                problem.hidden_reason,
                problem.hidden_note,
            )?;
            let record = RemovalRecord::again(
                PostKind::Problem,
                problem.created_at,
                problem.posted_by.map(MemberId::new),
                hiding.as_ref(),
                removal,
            );
            erase(&mut transaction, problem.id, &record).await?;
            transaction.commit().await?;
            Ok(true)
        };
        remove.await.map_err(failed("remove the Problem again"))
    }

    async fn keep_numbers_taken_through(&self, number: i64) -> Result<(), RepositoryError> {
        let keep = async {
            let mut transaction = self.pool.begin().await?;
            // A post takes its number while it holds a lock this one waits for, so no number
            // is handed out between reading the sequence and moving it, and the sequence never
            // moves back over one.
            sqlx::query!("LOCK TABLE problems IN SHARE MODE")
                .execute(&mut *transaction)
                .await?;
            sqlx::query!(
                "SELECT setval('problems_number_seq', $1)
                 FROM problems_number_seq
                 WHERE $1 > CASE WHEN is_called THEN last_value ELSE last_value - 1 END",
                number,
            )
            .fetch_optional(&mut *transaction)
            .await?;
            transaction.commit().await
        };
        keep.await
            .map_err(failed("keep the numbers of Removed Problems taken"))
    }
}

/// Whether the record of the **Problem** numbered `number` still names `member_id` as its
/// poster: they removed it themselves, or a maintainer did, while a cap may still count it.
async fn removed_by(
    connection: &mut PgConnection,
    number: i64,
    member_id: MemberId,
) -> Result<bool, sqlx::Error> {
    let recorded = sqlx::query_scalar!(
        r#"SELECT 1 AS "recorded!" FROM removed_posts
           WHERE kind = 'problem' AND number = $1 AND posted_by = $2"#,
        number,
        member_id.as_uuid(),
    )
    .fetch_optional(connection)
    .await?;
    Ok(recorded.is_some())
}

/// Deletes the **Problem** `problem_id` with a real `DELETE`, its **Votes**, its **Reports**,
/// the rows of its **Images** and its links to its **Categories** and **Tags** first, by
/// themselves rather than through the references, as the erase of a **Member** handles every
/// reference itself, and every Tag no other Problem carries; then stores `record`. Answers what
/// went, the keys of the Images included, whose objects the caller deletes once this commits.
async fn erase(
    connection: &mut PgConnection,
    problem_id: Uuid,
    record: &RemovalRecord,
) -> Result<RemovedProblem, sqlx::Error> {
    let votes = sqlx::query!("DELETE FROM votes WHERE problem_id = $1", problem_id)
        .execute(&mut *connection)
        .await?
        .rows_affected();
    let reports = sqlx::query!("DELETE FROM reports WHERE problem_id = $1", problem_id)
        .execute(&mut *connection)
        .await?
        .rows_affected();
    let images = sqlx::query_scalar!(
        "DELETE FROM problem_images WHERE problem_id = $1 RETURNING key",
        problem_id
    )
    .fetch_all(&mut *connection)
    .await?
    .iter()
    .map(|key| {
        // The schema holds only keys of 128 bits in lowercase hex.
        ImageKey::parse(key)
            .ok_or_else(|| sqlx::Error::Decode("an Image's key is no key the site writes".into()))
    })
    .collect::<Result<Vec<_>, _>>()?;
    let carried = unfile_and_untag(connection, problem_id).await?;
    delete_unused_tags(connection, &carried).await?;
    sqlx::query!("DELETE FROM problems WHERE id = $1", problem_id)
        .execute(&mut *connection)
        .await?;
    let hide = record.hide();
    sqlx::query!(
        "INSERT INTO removed_posts
             (kind, number, posted_at, removed_at, posted_by, removed_reason, hidden_at,
              hidden_reason)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        record.kind().name(),
        record.number(),
        record.posted_at(),
        record.removed_at(),
        record.posted_by().map(|poster| poster.as_uuid()),
        record.removed_reason().map(ReportReason::name),
        hide.map(|hide| hide.hidden_at),
        hide.map(|hide| hide.reason.name()),
    )
    .execute(connection)
    .await?;
    Ok(RemovedProblem {
        votes,
        reports,
        images,
    })
}

/// What was recorded when a **Problem** was hidden, from its columns, or `None` when it is
/// not **Hidden**.
fn stored_hiding(
    hidden_at: Option<OffsetDateTime>,
    reason: Option<String>,
    note: Option<String>,
) -> Result<Option<Hiding>, sqlx::Error> {
    let Some(hidden_at) = hidden_at else {
        return Ok(None);
    };
    // The schema holds a reason on every Hidden Problem, and only one of the four.
    let reason = reason
        .as_deref()
        .and_then(ReportReason::from_name)
        .ok_or_else(|| {
            sqlx::Error::Decode("a Hidden Problem has no reason the site knows".into())
        })?;
    Ok(Some(Hiding::from_storage(reason, note, hidden_at)))
}

/// Locks the row of the **Member** `member_id` until the transaction ends, and answers whether
/// there is one.
async fn lock_member(
    connection: &mut PgConnection,
    member_id: MemberId,
) -> Result<bool, sqlx::Error> {
    let locked = sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM members WHERE id = $1 FOR UPDATE"#,
        member_id.as_uuid(),
    )
    .fetch_optional(connection)
    .await?;
    Ok(locked.is_some())
}

/// The latest **Problem** `posted_by` posted with `title` and `description`, as stored, a
/// **Hidden** one included, other than the one numbered `except`: every stored Problem is still
/// on the site, and a **Removed** one has no row (ADR 0022).
async fn earlier_post(
    connection: &mut PgConnection,
    posted_by: MemberId,
    title: &str,
    description: &str,
    except: Option<i64>,
) -> Result<Option<EarlierProblem>, sqlx::Error> {
    let earlier = sqlx::query!(
        "SELECT number, created_at FROM problems
         WHERE posted_by = $1 AND title = $2 AND description = $3
           AND ($4::bigint IS NULL OR number <> $4)
         ORDER BY created_at DESC, id DESC
         LIMIT 1",
        posted_by.as_uuid(),
        title,
        description,
        except,
    )
    .fetch_optional(connection)
    .await?;
    Ok(earlier.map(|row| EarlierProblem {
        number: row.number,
        posted_at: row.created_at,
    }))
}

/// When each **Problem** posted after `after` was posted, a **Hidden** one and a **Removed**
/// one included: what the site-wide caps count (ADR 0019, ADR 0022).
async fn posted_after(
    connection: &mut PgConnection,
    after: OffsetDateTime,
) -> Result<Vec<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT created_at AS "posted_at!" FROM problems WHERE created_at > $1
           UNION ALL
           SELECT posted_at FROM removed_posts WHERE kind = 'problem' AND posted_at > $1"#,
        after,
    )
    .fetch_all(connection)
    .await
}

/// When each **Problem** `posted_by` posted after `after` was posted, a **Hidden** one and a
/// **Removed** one whose record still names them included: what the **Member's** caps count
/// (ADR 0019, ADR 0022). A maintainer's removal counts as the poster's own does.
async fn posted_by_member_after(
    connection: &mut PgConnection,
    posted_by: MemberId,
    after: OffsetDateTime,
) -> Result<Vec<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT created_at AS "posted_at!" FROM problems
           WHERE posted_by = $1 AND created_at > $2
           UNION ALL
           SELECT posted_at FROM removed_posts
           WHERE kind = 'problem' AND posted_by = $1 AND posted_at > $2"#,
        posted_by.as_uuid(),
        after,
    )
    .fetch_all(connection)
    .await
}

/// Stores `problem` as posted by `posted_by` and answers the number its column's default drew
/// (ADR 0018).
async fn insert_problem(
    connection: &mut PgConnection,
    problem: &Problem,
    posted_by: MemberId,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        "INSERT INTO problems (id, title, description, place, posted_by, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING number",
        problem.id(),
        problem.title(),
        problem.description(),
        problem.place(),
        posted_by.as_uuid(),
        problem.created_at(),
        problem.updated_at(),
    )
    .fetch_one(connection)
    .await
}

/// Files the **Problem** `problem_id` under `categories`.
async fn file_under(
    connection: &mut PgConnection,
    problem_id: Uuid,
    categories: &CategoryChoice,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO problem_categories (problem_id, category_slug)
         SELECT $1, unnest($2::text[])",
        problem_id,
        categories.slugs(),
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Puts `tags` on the **Problem** `problem_id`, creating each **Tag** nobody has used yet, and
/// answers how many of the Tags it created count toward the cap on new Tags: a Tag the form
/// reached by following a merge gets its row if it has none, but never counts (see
/// [`Tags::counts`]).
///
/// A Tag that exists keeps its row and display form, whatever spelling was typed. Of two
/// transactions creating the same Tag at once, the second waits on the unique folded form and,
/// once the first commits, reuses its row, so only the first may count it as created; the id
/// is issued here, never by the database.
async fn tag_with(
    connection: &mut PgConnection,
    problem_id: Uuid,
    tags: &Tags,
) -> Result<usize, sqlx::Error> {
    if tags.as_slice().is_empty() {
        return Ok(0);
    }
    // Inserted in order of folded form, so two posts creating the same new Tags wait on them
    // in the same order and never deadlock.
    let mut sorted: Vec<_> = tags.as_slice().iter().collect();
    sorted.sort_unstable_by_key(|tag| tag.folded());
    let (ids, (folded, display)): (Vec<Uuid>, (Vec<&str>, Vec<&str>)) = sorted
        .into_iter()
        .map(|tag| (Uuid::now_v7(), (tag.folded(), tag.display())))
        .unzip();
    // The no-op update locks a Tag that exists until this commits, so an edit or a removal
    // taking it off its last other Problem waits, then sees this link and keeps the row; if
    // that one deleted the row first, this waits for it and creates the Tag again.
    // A row this statement inserted has no `xmax`; one the update locked has this
    // transaction's.
    let rows = sqlx::query!(
        r#"INSERT INTO tags (id, folded, display)
           SELECT * FROM unnest($1::uuid[], $2::text[], $3::text[])
           ON CONFLICT (folded) DO UPDATE SET folded = EXCLUDED.folded
           RETURNING id, folded, xmax = 0 AS "created!""#,
        &ids,
        &folded as &[&str],
        &display as &[&str],
    )
    .fetch_all(&mut *connection)
    .await?;
    let created = rows
        .iter()
        .filter(|row| row.created && tags.counts(&row.folded))
        .count();
    let tag_ids: Vec<Uuid> = rows.into_iter().map(|row| row.id).collect();
    sqlx::query!(
        "INSERT INTO problem_tags (problem_id, tag_id) SELECT $1, unnest($2::uuid[])",
        problem_id,
        &tag_ids,
    )
    .execute(connection)
    .await?;
    Ok(created)
}

/// Writes the searched words of the **Problem** `problem_id`, which the `search` column reads
/// at the weight of **Place**, from the rows they mirror (spec #311 "Search", ADR 0023).
///
/// Read from the tables, in the transaction that wrote them, so they hold each Tag's stored
/// display form, not the spelling typed. No trigger writes them: spec #311 keeps out a write
/// the code cannot see, as ADR 0010 does. Whatever changes a Problem's Categories or Tags calls
/// this, or search goes stale without an error.
async fn classify(connection: &mut PgConnection, problem_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE problems
         SET classification = concat_ws(' ',
             (SELECT string_agg(name, ' ' ORDER BY position)
              FROM problem_categories JOIN categories ON slug = category_slug
              WHERE problem_id = $1),
             (SELECT string_agg(display, ' ' ORDER BY folded)
              FROM problem_tags JOIN tags ON id = tag_id
              WHERE problem_id = $1))
         WHERE id = $1",
        problem_id,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Whether `new` more **Tags** fit `cap` beside those the **Member** `member_id` created after
/// [`NewTagCap::counted_after`]. Inside a transaction that locks the Member, two forms of
/// theirs cannot both be let in by the same count.
async fn judge_new_tags(
    connection: &mut PgConnection,
    member_id: MemberId,
    cap: &NewTagCap,
    new: usize,
) -> Result<Result<(), TagCapReached>, sqlx::Error> {
    if new == 0 {
        return Ok(Ok(()));
    }
    let created = sqlx::query_scalar!(
        "SELECT created_at FROM tag_creations WHERE member_id = $1 AND created_at > $2",
        member_id.as_uuid(),
        cap.counted_after(),
    )
    .fetch_all(connection)
    .await?;
    Ok(cap.judge(&created, new))
}

/// Logs `count` **Tags** created by the **Member** `member_id` at `created_at`: who and when,
/// never which, since a Tag can hold a name. The ids are issued here, never by the database.
async fn log_tag_creations(
    connection: &mut PgConnection,
    member_id: MemberId,
    created_at: OffsetDateTime,
    count: usize,
) -> Result<(), sqlx::Error> {
    if count == 0 {
        return Ok(());
    }
    let ids: Vec<Uuid> = (0..count).map(|_| Uuid::now_v7()).collect();
    sqlx::query!(
        "INSERT INTO tag_creations (id, member_id, created_at)
         SELECT unnest($1::uuid[]), $2, $3",
        &ids,
        member_id.as_uuid(),
        created_at,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Locks, in one statement and in order of folded form, every **Tag** the **Problem**
/// `problem_id` carries and every one of `tags` that exists, and answers how many of `tags`
/// have no row and are not reached by following a merge: the ones the post or edit would
/// create that the cap on new Tags counts (see [`Tags::countable`]).
///
/// An edit then takes no other Tag lock out of that order, so two edits swapping Tags between
/// two Problems never deadlock. A Tag locked cannot be deleted before this commits, so it is
/// not created again behind the count; one another transaction creates meanwhile is counted
/// as new and then reused, which only errs on the side of the cap.
async fn lock_tags(
    connection: &mut PgConnection,
    problem_id: Uuid,
    tags: &Tags,
) -> Result<usize, sqlx::Error> {
    let folded: Vec<&str> = tags.as_slice().iter().map(Tag::folded).collect();
    let locked = sqlx::query_scalar!(
        "SELECT folded FROM tags
         WHERE id IN (SELECT tag_id FROM problem_tags WHERE problem_id = $1)
            OR folded = ANY($2::text[])
         ORDER BY folded
         FOR UPDATE",
        problem_id,
        &folded as &[&str],
    )
    .fetch_all(connection)
    .await?;
    Ok(tags
        .countable()
        .filter(|tag| !locked.iter().any(|row| row == tag.folded()))
        .count())
}

/// Takes the **Problem** `problem_id` out of every **Category** and every **Tag** off it, and
/// answers the ids of the Tags it carried, for [`delete_unused_tags`].
async fn unfile_and_untag(
    connection: &mut PgConnection,
    problem_id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query!(
        "DELETE FROM problem_categories WHERE problem_id = $1",
        problem_id
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query_scalar!(
        "DELETE FROM problem_tags WHERE problem_id = $1 RETURNING tag_id",
        problem_id
    )
    .fetch_all(connection)
    .await
}

/// Deletes each **Tag** of `tag_ids` that no **Problem** carries now, a **Hidden** one counted:
/// a Tag can hold a name, so it does not outlive its last Problem (spec #311).
async fn delete_unused_tags(
    connection: &mut PgConnection,
    tag_ids: &[Uuid],
) -> Result<u64, sqlx::Error> {
    if tag_ids.is_empty() {
        return Ok(0);
    }
    // Locked first, in order of folded form, by a statement of its own: a post or an edit
    // putting one of them on another Problem holds its row until it commits, so this waits,
    // and the delete's own later snapshot then sees that Problem's link.
    sqlx::query!(
        "SELECT id FROM tags WHERE id = ANY($1) ORDER BY folded FOR UPDATE",
        tag_ids,
    )
    .fetch_all(&mut *connection)
    .await?;
    let deleted = sqlx::query!(
        "DELETE FROM tags
         WHERE id = ANY($1)
           AND NOT EXISTS (SELECT 1 FROM problem_tags WHERE tag_id = tags.id)",
        tag_ids,
    )
    .execute(connection)
    .await?
    .rows_affected();
    Ok(deleted)
}

/// Whether the **Problem** `problem_id` is filed under exactly the **Categories** of
/// `revision` and carries exactly its **Tags**, each compared as a set, a Tag by its folded
/// form.
async fn stored_as(
    connection: &mut PgConnection,
    problem_id: Uuid,
    revision: &Revision<'_>,
) -> Result<bool, sqlx::Error> {
    let folded: Vec<&str> = revision.tags.as_slice().iter().map(Tag::folded).collect();
    sqlx::query_scalar!(
        r#"SELECT
               ARRAY(SELECT category_slug FROM problem_categories
                     WHERE problem_id = $1 ORDER BY category_slug)
                   = ARRAY(SELECT unnest($2::text[]) ORDER BY 1)
               AND ARRAY(SELECT folded FROM problem_tags JOIN tags ON id = tag_id
                         WHERE problem_id = $1 ORDER BY folded)
                   = ARRAY(SELECT unnest($3::text[]) ORDER BY 1)
               AS "same!""#,
        problem_id,
        revision.categories.slugs(),
        &folded as &[&str],
    )
    .fetch_one(connection)
    .await
}

/// Locks every **Problem** that carries one of `tags`, a **Hidden** one included, in order of
/// id, then the rows of `tags` that exist, in order of folded form.
///
/// A Problem before its Tags, as an edit and a removal lock them, so a command and an edit of
/// a Problem it touches never deadlock: one waits for the other. A Problem a post puts one of
/// `tags` on meanwhile waits on the Tag's lock, and is found by the statements that follow.
async fn lock_carriers(connection: &mut PgConnection, tags: &[&Tag]) -> Result<(), sqlx::Error> {
    let folded: Vec<&str> = tags.iter().map(|tag| tag.folded()).collect();
    sqlx::query!(
        "SELECT id FROM problems
         WHERE id IN (SELECT problem_id FROM problem_tags
                      WHERE tag_id IN (SELECT id FROM tags WHERE folded = ANY($1::text[])))
         ORDER BY id
         FOR UPDATE",
        &folded as &[&str],
    )
    .fetch_all(&mut *connection)
    .await?;
    sqlx::query!(
        "SELECT id FROM tags WHERE folded = ANY($1::text[]) ORDER BY folded FOR UPDATE",
        &folded as &[&str],
    )
    .fetch_all(connection)
    .await?;
    Ok(())
}

/// The ids of the **Problems** that carry `tag`, a **Hidden** one included.
async fn carriers_of(connection: &mut PgConnection, tag: &Tag) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT problem_id FROM problem_tags
         WHERE tag_id IN (SELECT id FROM tags WHERE folded = $1)
         ORDER BY problem_id",
        tag.folded(),
    )
    .fetch_all(connection)
    .await
}

/// Takes `tag` off every **Problem** and deletes its row, as a refusal and a merge do.
async fn drop_tag(connection: &mut PgConnection, tag: &Tag) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM problem_tags WHERE tag_id IN (SELECT id FROM tags WHERE folded = $1)",
        tag.folded(),
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!("DELETE FROM tags WHERE folded = $1", tag.folded())
        .execute(connection)
        .await?;
    Ok(())
}

/// Records that `from` stands for `into` from then on, and so does every folded form that stood
/// for `from` or for `into`, so a merge of a merge's target moves what was merged into it along;
/// `into` itself stands for nothing else any more, so merging back undoes a merge. When the two
/// fold alike, nothing stands for `from` but itself.
async fn remember_merge(
    connection: &mut PgConnection,
    from: &Tag,
    into: &Tag,
) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM merged_tags WHERE folded = $1", into.folded())
        .execute(&mut *connection)
        .await?;
    // SQL never folds a Tag, so the targets are folded here, from their display forms.
    let recorded = sqlx::query!("SELECT folded, display FROM merged_tags FOR UPDATE")
        .fetch_all(&mut *connection)
        .await?;
    let mut moved = Vec::new();
    for row in recorded {
        let target = stored_tag(&row.display)?;
        if target == *from || target == *into {
            moved.push(row.folded);
        }
    }
    sqlx::query!(
        "UPDATE merged_tags SET display = $2 WHERE folded = ANY($1::text[])",
        &moved,
        into.display(),
    )
    .execute(&mut *connection)
    .await?;
    if from != into {
        sqlx::query!(
            "INSERT INTO merged_tags (folded, display) VALUES ($1, $2)
             ON CONFLICT (folded) DO UPDATE SET display = EXCLUDED.display",
            from.folded(),
            into.display(),
        )
        .execute(connection)
        .await?;
    }
    Ok(())
}

/// The **Tag** a display form stored by a merge names. Only a Tag's display form is stored, so
/// one out of shape is a row this code did not write.
fn stored_tag(display: &str) -> Result<Tag, sqlx::Error> {
    Tag::new(display).map_err(|error| sqlx::Error::Decode(Box::new(error)))
}

/// Logs why storage failed, since the use case is told only that it did.
fn failed(action: &'static str) -> impl FnOnce(sqlx::Error) -> RepositoryError {
    move |error| {
        tracing::error!(%error, "cannot {action}");
        RepositoryError
    }
}
