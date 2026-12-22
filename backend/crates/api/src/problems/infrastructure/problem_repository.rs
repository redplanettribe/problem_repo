use domain::images::ImageKey;
use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::{
    CountedPosts, EarlierProblem, Editing, Posting, ProblemRepository, ProblemState,
    RemovedProblem, Removing, Revision,
};
use domain::problems::{
    CapReached, CapsInForce, CategoryChoice, Hiding, ListedRemoval, NewTagCap, PostKind,
    PostingCap, Problem, RemovalRecord, Remover, Tag, Tags,
};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::removal_records::{self, removed, removed_by, store_removal, stored_hiding};
use super::storage::{classify, delete_unused_tags, failed};
use super::tags_of_a_post::claim_tags;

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
            let fills_site_cap =
                match judge_new_problem(&mut transaction, problem, posted_by, caps).await? {
                    Ok(fills_site_cap) => fills_site_cap,
                    Err(NotPostable::AlreadyPosted(earlier)) => {
                        return Ok(Posting::AlreadyPosted(earlier));
                    }
                    Err(NotPostable::CapReached(reached)) => {
                        return Ok(Posting::CapReached(reached));
                    }
                };
            let posted_at = problem.created_at();
            let claimed =
                claim_tags(&mut transaction, posted_by, posted_at, &[], tags, new_tags).await?;
            let tag_ids = match claimed {
                Ok(tag_ids) => tag_ids,
                Err(reached) => return Ok(Posting::TagCapReached(reached)),
            };
            let number =
                store_problem(&mut transaction, problem, categories, &tag_ids, posted_by).await?;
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
            counted_posts(&mut connection, member_id, after).await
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
                if removed_by(&mut transaction, PostKind::Problem, number, member_id).await? {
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
            let carried = tags_on(&mut transaction, problem.id).await?;
            let claimed = claim_tags(
                &mut transaction,
                edited_by,
                edited_at,
                &carried,
                revision.tags,
                new_tags,
            )
            .await?;
            let tag_ids = match claimed {
                Ok(tag_ids) => tag_ids,
                Err(reached) => return Ok(Editing::TagCapReached(reached)),
            };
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
            unfile_and_untag(&mut transaction, problem.id).await?;
            file_under(&mut transaction, problem.id, revision.categories).await?;
            tag_with(&mut transaction, problem.id, &tag_ids).await?;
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
        removal_records::forget_posters_before(self.pool, PostKind::Problem, posted_before)
            .await
            .map_err(failed("forget the posters of Removed Problems"))
    }

    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError> {
        let remove = async {
            let mut transaction = self.pool.begin().await?;
            if removed(&mut *transaction, PostKind::Problem, removal.number).await? {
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

/// Deletes the **Problem** `problem_id` with a real `DELETE`, its **Votes**, its **Reports**,
/// every statement that a **Solution** addresses it, the rows of its **Images** and its links to
/// its **Categories** and **Tags** first, by
/// themselves rather than through the references, as the erase of a **Member** handles every
/// reference itself, and every Tag no other post carries; then stores `record`. Answers what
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
    // In the order of their key, as the erasure of a Member locks the ones they made.
    sqlx::query!(
        "SELECT FROM solution_addresses_problem WHERE problem_id = $1
         ORDER BY solution_id, problem_id FOR UPDATE",
        problem_id
    )
    .execute(&mut *connection)
    .await?;
    // Whoever made them; the Solutions they are about stay (ADR 0022).
    sqlx::query!(
        "DELETE FROM solution_addresses_problem WHERE problem_id = $1",
        problem_id
    )
    .execute(&mut *connection)
    .await?;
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
    let carried = tags_on(connection, problem_id).await?;
    unfile_and_untag(connection, problem_id).await?;
    delete_unused_tags(connection, &carried).await?;
    sqlx::query!("DELETE FROM problems WHERE id = $1", problem_id)
        .execute(&mut *connection)
        .await?;
    store_removal(connection, record).await?;
    Ok(RemovedProblem {
        votes,
        reports,
        images,
    })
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

/// Why a **Member** may not post a new **Problem**, whether alone or with a **Solution**.
pub enum NotPostable {
    /// They already posted it, and it is still on the site.
    AlreadyPosted(EarlierProblem),
    /// A posting cap is reached.
    CapReached(CapReached),
}

/// Whether `posted_by` may post `problem`, and if so the site-wide cap it fills: the duplicate
/// check, then `caps`. The caller holds the **Member's** row locked, so that two posts of theirs cannot both be let in; a
/// post of a **Solution** with a new **Problem** asks this too.
pub async fn judge_new_problem(
    connection: &mut PgConnection,
    problem: &Problem,
    posted_by: MemberId,
    caps: &CapsInForce,
) -> Result<Result<Option<PostingCap>, NotPostable>, sqlx::Error> {
    let (title, description) = (problem.title(), problem.description());
    let earlier = earlier_post(connection, posted_by, title, description, None).await?;
    if let Some(earlier) = earlier {
        return Ok(Err(NotPostable::AlreadyPosted(earlier)));
    }
    let counted = counted_posts(connection, posted_by, caps.counted_after()).await?;
    Ok(caps
        .judge(counted.stored())
        .map_err(NotPostable::CapReached))
}

/// Stores `problem` as posted by `posted_by`, filed under `categories` and carrying the **Tags**
/// `tag_ids`, with the searched words both add to it, and answers its number.
pub async fn store_problem(
    connection: &mut PgConnection,
    problem: &Problem,
    categories: &CategoryChoice,
    tag_ids: &[Uuid],
    posted_by: MemberId,
) -> Result<i64, sqlx::Error> {
    let number = insert_problem(connection, problem, posted_by).await?;
    file_under(connection, problem.id(), categories).await?;
    tag_with(connection, problem.id(), tag_ids).await?;
    classify(connection, problem.id()).await?;
    Ok(number)
}

/// The latest **Problem** `posted_by` posted with `title` and `description`, as stored, a
/// **Hidden** one included, other than the one numbered `except`: every stored Problem is still
/// on the site, and a **Removed** one has no row (ADR 0022).
pub async fn earlier_post(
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

/// When each **Problem** the caps on `member_id` count, those posted after `after`, was posted.
async fn counted_posts(
    connection: &mut PgConnection,
    member_id: MemberId,
    after: OffsetDateTime,
) -> Result<CountedPosts, sqlx::Error> {
    Ok(CountedPosts {
        across_the_site: posted_after(connection, after).await?,
        by_the_member: posted_by_member_after(connection, member_id, after).await?,
    })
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

/// Puts the **Tags** `tag_ids` on the **Problem** `problem_id`.
async fn tag_with(
    connection: &mut PgConnection,
    problem_id: Uuid,
    tag_ids: &[Uuid],
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO problem_tags (problem_id, tag_id) SELECT $1, unnest($2::uuid[])",
        problem_id,
        tag_ids,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// The ids of the **Tags** the **Problem** `problem_id` carries.
async fn tags_on(
    connection: &mut PgConnection,
    problem_id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT tag_id FROM problem_tags WHERE problem_id = $1",
        problem_id
    )
    .fetch_all(connection)
    .await
}

/// Takes the **Problem** `problem_id` out of every **Category** and every **Tag** off it. The
/// caller then deletes the Tags no post carries any more, with [`delete_unused_tags`].
async fn unfile_and_untag(
    connection: &mut PgConnection,
    problem_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM problem_categories WHERE problem_id = $1",
        problem_id
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!("DELETE FROM problem_tags WHERE problem_id = $1", problem_id)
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
