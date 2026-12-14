use domain::images::ImageKey;
use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::{
    CountedPosts, EarlierProblem, Editing, Posting, ProblemRepository, ProblemState,
    RemovedProblem, Removing, Revision,
};
use domain::problems::{
    CapsInForce, CategoryChoice, Hiding, ListedRemoval, Problem, RemovalRecord, Remover,
    StoredPosts, Tag, Tags,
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
            let number = insert_problem(&mut transaction, problem, posted_by).await?;
            file_under(&mut transaction, problem.id(), categories).await?;
            tag_with(&mut transaction, problem.id(), tags).await?;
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
            lock_tags(&mut transaction, problem.id, revision.tags).await?;
            let carried = unfile_and_untag(&mut transaction, problem.id).await?;
            file_under(&mut transaction, problem.id, revision.categories).await?;
            tag_with(&mut transaction, problem.id, revision.tags).await?;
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
         VALUES ('problem', $1, $2, $3, $4, $5, $6, $7)",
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

/// Puts `tags` on the **Problem** `problem_id`, creating each **Tag** nobody has used yet.
///
/// A Tag that exists keeps its row and display form, whatever spelling was typed. Of two
/// transactions creating the same Tag at once, the second waits on the unique folded form and,
/// once the first commits, reuses its row; the id is issued here, never by the database.
async fn tag_with(
    connection: &mut PgConnection,
    problem_id: Uuid,
    tags: &Tags,
) -> Result<(), sqlx::Error> {
    if tags.as_slice().is_empty() {
        return Ok(());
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
    let tag_ids = sqlx::query_scalar!(
        "INSERT INTO tags (id, folded, display)
         SELECT * FROM unnest($1::uuid[], $2::text[], $3::text[])
         ON CONFLICT (folded) DO UPDATE SET folded = EXCLUDED.folded
         RETURNING id",
        &ids,
        &folded as &[&str],
        &display as &[&str],
    )
    .fetch_all(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO problem_tags (problem_id, tag_id) SELECT $1, unnest($2::uuid[])",
        problem_id,
        &tag_ids,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Locks, in one statement and in order of folded form, every **Tag** the **Problem**
/// `problem_id` carries and every one of `tags` that exists: an edit then takes no other Tag
/// lock out of that order, so two edits swapping Tags between two Problems never deadlock.
async fn lock_tags(
    connection: &mut PgConnection,
    problem_id: Uuid,
    tags: &Tags,
) -> Result<(), sqlx::Error> {
    let folded: Vec<&str> = tags.as_slice().iter().map(Tag::folded).collect();
    sqlx::query!(
        "SELECT id FROM tags
         WHERE id IN (SELECT tag_id FROM problem_tags WHERE problem_id = $1)
            OR folded = ANY($2::text[])
         ORDER BY folded
         FOR UPDATE",
        problem_id,
        &folded as &[&str],
    )
    .fetch_all(connection)
    .await?;
    Ok(())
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
) -> Result<(), sqlx::Error> {
    if tag_ids.is_empty() {
        return Ok(());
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
    sqlx::query!(
        "DELETE FROM tags
         WHERE id = ANY($1)
           AND NOT EXISTS (SELECT 1 FROM problem_tags WHERE tag_id = tags.id)",
        tag_ids,
    )
    .execute(connection)
    .await?;
    Ok(())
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

/// Logs why storage failed, since the use case is told only that it did.
fn failed(action: &'static str) -> impl FnOnce(sqlx::Error) -> RepositoryError {
    move |error| {
        tracing::error!(%error, "cannot {action}");
        RepositoryError
    }
}
