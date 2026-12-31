use domain::comments::application::{
    CommentEditing, CommentRemoving, CommentRepository, CommentShownAgain, EarlierComment,
    NewComment, NotWritten, RemovedComment, ReplyPlace, SentTo, WriteStored, WrittenComment,
};
use domain::comments::{
    AnsweredComment, CommentState, CommentText, NotHideable, NotShowable, Reach, StoredComment,
};
use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::CountedPosts;
use domain::problems::{CapsInForce, Hiding, ListedRemoval, PostId, PostKind, PostNumber, Remover};
use domain::reports::ReportReason;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::erasure::{LockedWithReplies, erase, lock_with_replies, removed, removed_by};

/// The **Comments** in Postgres, those under a **Problem** and those under a **Solution** in one
/// table, for the writes a use case makes. It reads `problems` and `solutions` directly, not
/// through `visible_problems!` and `visible_solutions!`, since a **Hidden** **Post** is one it
/// must find, to refuse a **Comment** there and to let one there be removed, hidden or shown again.
pub struct PgCommentRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgCommentRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl CommentRepository for PgCommentRepository<'_> {
    async fn write(
        &self,
        comment: &NewComment,
        sent_to: SentTo,
        posted_by: MemberId,
        caps: &CapsInForce,
    ) -> Result<Result<WriteStored, NotWritten>, RepositoryError> {
        let write = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Member's row serialises their Comments, so a second one waits here and
            // then sees the first, for the repeat and their caps alike. Those of other Members are
            // not locked out, so the site-wide caps may overshoot by a few.
            //
            // The Member, then the Post, then the Comments by ascending number: the one order
            // every write on Comments takes, so that no two wait for each other (spec #480).
            if !lock_member(&mut transaction, posted_by).await? {
                return Ok(Err(NotWritten::NoMember));
            }
            let judged = match sent_to {
                SentTo::Post(post) => lock_open_post(&mut transaction, post)
                    .await?
                    .map(|destination| (destination, None)),
                SentTo::Comment(number) => lock_answered(&mut transaction, number)
                    .await?
                    .map(|(destination, answered)| (destination, Some(answered))),
            };
            let (destination, answered) = match judged {
                Ok(open) => open,
                Err(refused) => return Ok(Err(refused)),
            };
            let earlier =
                earlier_comment(&mut transaction, comment, destination, posted_by).await?;
            if let Some(earlier) = earlier {
                return Ok(Err(NotWritten::AlreadyWritten(earlier)));
            }
            // After the repeat: the last Reply a Comment takes, sent twice, is no error.
            if let Some(answered) = answered {
                let replies = count_replies(&mut transaction, answered.hangs_under()).await?;
                if let Err(refused) = answered.judge(replies) {
                    return Ok(Err(refused.into()));
                }
            }
            let counted =
                counted_comments(&mut transaction, posted_by, caps.counted_after()).await?;
            let fills_site_cap = match caps.judge(counted.stored()) {
                Ok(fills_site_cap) => fills_site_cap,
                Err(reached) => return Ok(Err(NotWritten::CapReached(reached))),
            };
            let number = insert(&mut transaction, comment, destination, posted_by).await?;
            transaction.commit().await?;
            Ok(Ok(WriteStored {
                comment: destination.holding(number),
                fills_site_cap,
            }))
        };
        write.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot write the Comment");
            RepositoryError
        })
    }

    async fn edit(
        &self,
        number: i64,
        edited_by: MemberId,
        text: Option<&CommentText>,
        edited_at: OffsetDateTime,
    ) -> Result<CommentEditing, RepositoryError> {
        let edit = async {
            let mut transaction = self.pool.begin().await?;
            // The locks of a write, in its order. Only the row edited is locked among the Comments:
            // nothing above it or under it is judged.
            if !lock_member(&mut transaction, edited_by).await? {
                return Ok(CommentEditing::NoMember);
            }
            let Some((post, _)) = place_of(&mut transaction, number).await? else {
                return Ok(CommentEditing::NoComment);
            };
            let Some(post) = lock_post(&mut transaction, post).await? else {
                return Ok(CommentEditing::NoComment);
            };
            // Someone else's is answered as no Comment, whoever can see it, and a placeholder is
            // posted by nobody.
            let stored = sqlx::query!(
                r#"SELECT text, hidden_at IS NOT NULL AS "hidden!" FROM comments
                   WHERE number = $1 AND posted_by = $2 FOR UPDATE"#,
                number,
                edited_by.as_uuid(),
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(stored) = stored else {
                return Ok(CommentEditing::NoComment);
            };
            if post.hidden {
                return Ok(CommentEditing::HiddenPost);
            }
            if stored.hidden {
                return Ok(CommentEditing::Hidden);
            }
            let Some(text) = text else {
                return Ok(CommentEditing::Refused);
            };
            if stored.text.as_deref() == Some(text.as_str()) {
                return Ok(CommentEditing::Unchanged);
            }
            sqlx::query!(
                "UPDATE comments SET text = $2, edited_at = $3 WHERE number = $1",
                number,
                text.as_str(),
                edited_at,
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(CommentEditing::Edited)
        };
        edit.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot edit the Comment");
            RepositoryError
        })
    }

    async fn remove(
        &self,
        number: i64,
        remover: Remover,
        reach: Reach,
        removed_at: OffsetDateTime,
    ) -> Result<CommentRemoving, RepositoryError> {
        let remove = async {
            let mut transaction = self.pool.begin().await?;
            // The locks of a write, in its order: the Member, the Post, then the Comments by
            // ascending number.
            if let Some(member_id) = remover.poster() {
                if !lock_member(&mut transaction, member_id).await? {
                    return Ok(CommentRemoving::NoMember);
                }
                if removed_by(&mut transaction, number, member_id).await? {
                    return Ok(CommentRemoving::AlreadyRemoved);
                }
            } else {
                lock_posters(&mut transaction, number, reach).await?;
            }
            let removed = remove_if_removable(
                &mut transaction,
                number,
                reach,
                remover.poster(),
                remover.reason(),
                removed_at,
            )
            .await?;
            let Some(removed) = removed else {
                return Ok(CommentRemoving::NoComment);
            };
            transaction.commit().await?;
            Ok(CommentRemoving::Removed(removed))
        };
        remove.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot remove the Comment");
            RepositoryError
        })
    }

    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError> {
        let ListedRemoval {
            number,
            removed_at,
            reason,
        } = *removal;
        let remove = async {
            let mut transaction = self.pool.begin().await?;
            if removed(&mut *transaction, number).await? {
                return Ok(false);
            }
            // The locks of a maintainer's removal, as nobody is logged in here either.
            let reach = Reach::Alone;
            lock_posters(&mut transaction, number, reach).await?;
            let gone =
                remove_if_removable(&mut transaction, number, reach, None, reason, removed_at)
                    .await?;
            transaction.commit().await?;
            Ok(gone.is_some())
        };
        remove.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot remove the Comment again");
            RepositoryError
        })
    }

    async fn keep_numbers_taken_through(&self, number: i64) -> Result<(), RepositoryError> {
        let keep = async {
            let mut transaction = self.pool.begin().await?;
            // As for Problems: a Comment takes its number while it holds a lock this one waits for,
            // so the sequence never moves back over one.
            sqlx::query!("LOCK TABLE comments IN SHARE MODE")
                .execute(&mut *transaction)
                .await?;
            sqlx::query!(
                "SELECT setval('comments_number_seq', $1)
                 FROM comments_number_seq
                 WHERE $1 > CASE WHEN is_called THEN last_value ELSE last_value - 1 END",
                number,
            )
            .fetch_optional(&mut *transaction)
            .await?;
            transaction.commit().await
        };
        keep.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot keep the numbers of Removed Comments taken");
            RepositoryError
        })
    }

    async fn forget_posters_before(
        &self,
        written_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "UPDATE removed_comments SET posted_by = NULL
             WHERE posted_by IS NOT NULL AND written_at < $1",
            written_before,
        )
        .execute(self.pool)
        .await
        .map_err(|error| {
            tracing::error!(%error, "cannot forget who posted Removed Comments");
            RepositoryError
        })?;
        Ok(())
    }

    async fn hide(
        &self,
        number: i64,
        reach: Reach,
        hiding: &Hiding,
    ) -> Result<Result<u64, NotHideable>, RepositoryError> {
        let hide = async {
            let mut transaction = self.pool.begin().await?;
            // The locks of a write, in its order, but the Member's: a hide counts toward nobody's
            // caps and names nobody.
            let Some((_, rows)) = lock_around(&mut transaction, number).await? else {
                return Ok(Err(NotHideable::NoComment));
            };
            let replies = match rows.states().replies_to_hide(number, reach) {
                Ok(replies) => replies,
                Err(refused) => return Ok(Err(refused)),
            };
            sqlx::query!(
                "UPDATE comments
                 SET hidden_at = $3, hidden_reason = $4, hidden_note = $5,
                     hidden_with_comment = number <> $1
                 WHERE number = $1 OR number = ANY($2)",
                number,
                &replies,
                hiding.hidden_at(),
                hiding.reason().name(),
                hiding.note(),
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(Ok(replies.len() as u64))
        };
        hide.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot hide the Comment");
            RepositoryError
        })
    }

    async fn unhide(
        &self,
        number: i64,
        reach: Reach,
    ) -> Result<Result<CommentShownAgain, NotShowable>, RepositoryError> {
        let unhide = async {
            let mut transaction = self.pool.begin().await?;
            let Some((_, rows)) = lock_around(&mut transaction, number).await? else {
                return Ok(Err(NotShowable::NoComment));
            };
            let replies = match rows.states().replies_to_show(number, reach) {
                Ok(replies) => replies,
                Err(refused) => return Ok(Err(refused)),
            };
            let hiding = match rows.numbered(number) {
                Some(comment) => comment.hiding()?,
                None => None,
            };
            let Some(hiding) = hiding else {
                return Ok(Err(NotShowable::NotHidden));
            };
            sqlx::query!(
                "UPDATE comments
                 SET hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL,
                     hidden_with_comment = false
                 WHERE number = $1 OR number = ANY($2)",
                number,
                &replies,
            )
            .execute(&mut *transaction)
            .await?;
            // A Reply left Hidden was left so on purpose, so a later hide of the Comment, for
            // another reason, must not bring it back when that one ends.
            sqlx::query!(
                "UPDATE comments SET hidden_with_comment = false
                 WHERE hidden_with_comment
                   AND replies_to = (SELECT id FROM comments WHERE number = $1)",
                number,
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(Ok(CommentShownAgain {
                hiding,
                replies: replies.len() as u64,
            }))
        };
        unhide.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot show the Comment again");
            RepositoryError
        })
    }

    async fn counted_comments(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            counted_comments(&mut connection, member_id, after).await
        };
        read.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot read when the Comments the caps count were written");
            RepositoryError
        })
    }
}

/// Locks the row of the **Member** `member_id` until the transaction ends, and answers whether
/// they are still on the site.
///
/// No stronger, so a row that only names the Member may be stored meanwhile, and whoever removes a
/// **Post** may lock the **Members** its records will name: two who remove **Posts** the other
/// commented under would else wait for each other.
pub async fn lock_member(
    transaction: &mut PgConnection,
    member_id: MemberId,
) -> Result<bool, sqlx::Error> {
    let locked = sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM members WHERE id = $1 FOR NO KEY UPDATE"#,
        member_id.as_uuid(),
    )
    .fetch_optional(transaction)
    .await?;
    Ok(locked.is_some())
}

/// Locks the **Post** of the **Comment** numbered `number` and what is around it, and removes it as
/// far as `reach` says, at `removed_at` and for `reason` when a maintainer does; or answers `None`,
/// with nothing changed, when it is no **Comment** that `poster` may remove, or a maintainer when
/// `None`. The caller holds the locks on the **Members**, which go first.
async fn remove_if_removable(
    transaction: &mut PgConnection,
    number: i64,
    reach: Reach,
    poster: Option<MemberId>,
    reason: Option<ReportReason>,
    removed_at: OffsetDateTime,
) -> Result<Option<RemovedComment>, sqlx::Error> {
    let Some((post, rows)) = lock_around(transaction, number).await? else {
        return Ok(None);
    };
    let removable = rows
        .numbered(number)
        .is_some_and(|comment| comment.is_removable_by(poster));
    if !removable {
        return Ok(None);
    }
    let numbers = rows.judged().reached_from(number, reach);
    let erased = erase(transaction, post, &[rows], &numbers, reason, removed_at).await?;
    Ok(Some(RemovedComment {
        replies: numbers.len() as u64 - 1,
        reports: erased.reports,
        leaves_placeholder: erased.leaves_placeholder,
    }))
}

/// Locks the rows of the **Members** whom the records of a maintainer's removal of the **Comment**
/// numbered `number` will name, until the transaction ends.
///
/// Storing a record that names a **Member** waits while they are leaving, which in turn waits for
/// their **Comments**: locked first, the two never wait for each other. No stronger, so that they
/// may write meanwhile. A **Reply** by somebody else, stored between this and the lock on the
/// **Comment** above it, is the one whose **Member** is not locked here; should they be leaving at
/// that very moment, the database refuses one of the two and nothing is half done.
async fn lock_posters(
    transaction: &mut PgConnection,
    number: i64,
    reach: Reach,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "SELECT FROM members
         WHERE id IN (
             SELECT posted_by FROM comments
             WHERE number = $1
                OR ($2 AND replies_to = (SELECT id FROM comments WHERE number = $1))
         )
         ORDER BY id FOR KEY SHARE",
        number,
        reach == Reach::WithReplies,
    )
    .execute(transaction)
    .await?;
    Ok(())
}

/// The `problem_id` and the `solution_id` of the row of a **Comment** under `post`: exactly one of
/// them names the **Post**, as the table's check asks.
pub(super) const fn post_columns(post: PostId) -> (Option<Uuid>, Option<Uuid>) {
    match post.kind {
        PostKind::Problem => (Some(post.id), None),
        PostKind::Solution => (None, Some(post.id)),
    }
}

/// Where a **Comment** goes, once it is judged and what it hangs from is locked.
#[derive(Clone, Copy)]
struct Destination {
    post: PostNumber,
    /// The id of `post` among the **Posts** of its kind.
    post_id: Uuid,
    /// Where it hangs when it is a **Reply**.
    reply: Option<ReplyPlace>,
}

impl Destination {
    /// The **Comment** numbered `number`, at this place.
    const fn holding(self, number: i64) -> WrittenComment {
        WrittenComment {
            number,
            post: self.post,
            reply: self.reply,
        }
    }

    /// The `problem_id` and the `solution_id` of a row at this place.
    const fn post_columns(self) -> (Option<Uuid>, Option<Uuid>) {
        post_columns(PostId {
            kind: self.post.kind,
            id: self.post_id,
        })
    }

    /// The number of the **Comment** a row at this place hangs under, if it is a **Reply**.
    fn hangs_under(self) -> Option<i64> {
        self.reply.map(|place| place.hangs_under)
    }
}

/// A **Post** as a **Comment** or a **Vote** on one is judged against it.
pub(super) struct FoundPost {
    id: Uuid,
    pub(super) hidden: bool,
}

/// Locks `post` until the transaction ends, **Hidden** or not, and answers it if it is there.
pub(super) async fn lock_post(
    transaction: &mut PgConnection,
    post: PostNumber,
) -> Result<Option<FoundPost>, sqlx::Error> {
    // Shared, so two Comments under one Post, or Votes on them, do not wait for each other, while a
    // hide or a removal of the Post waits for them all.
    match post.kind {
        PostKind::Problem => {
            sqlx::query_as!(
                FoundPost,
                r#"SELECT id, hidden_at IS NOT NULL AS "hidden!" FROM problems
                   WHERE number = $1 FOR SHARE"#,
                post.number,
            )
            .fetch_optional(transaction)
            .await
        }
        PostKind::Solution => {
            sqlx::query_as!(
                FoundPost,
                r#"SELECT id, hidden_at IS NOT NULL AS "hidden!" FROM solutions
                   WHERE number = $1 FOR SHARE"#,
                post.number,
            )
            .fetch_optional(transaction)
            .await
        }
    }
}

/// Locks the **Post** of the row numbered `number`, **Hidden** or not, then the row directly under it
/// that is this one or the one above it, with every **Reply** there, until the transaction ends; or
/// answers `None` when there is no such row, or none any more.
///
/// The removal of the whole **Post** waits for this lock, or this finds nothing after it.
async fn lock_around(
    transaction: &mut PgConnection,
    number: i64,
) -> Result<Option<(PostNumber, LockedWithReplies)>, sqlx::Error> {
    let Some((post, above)) = place_of(transaction, number).await? else {
        return Ok(None);
    };
    if lock_post(transaction, post).await?.is_none() {
        return Ok(None);
    }
    let rows = lock_with_replies(transaction, above.unwrap_or(number)).await?;
    Ok(rows.map(|rows| (post, rows)))
}

/// Locks `post` as [`lock_post`] does and answers the place directly under it, if it is there and
/// not **Hidden**.
async fn lock_open_post(
    transaction: &mut PgConnection,
    post: PostNumber,
) -> Result<Result<Destination, NotWritten>, sqlx::Error> {
    Ok(match lock_post(transaction, post).await? {
        None => Err(NotWritten::NoPost),
        Some(FoundPost { hidden: true, .. }) => Err(NotWritten::HiddenPost),
        Some(FoundPost { id, .. }) => Ok(Destination {
            post,
            post_id: id,
            reply: None,
        }),
    })
}

/// Locks the **Post** of the **Comment** numbered `number`, then that **Comment** and the one
/// above it, until the transaction ends, and answers where a **Reply** to it goes and the
/// **Comment** answered, if both are open. How many **Replies** it has is not judged here.
async fn lock_answered(
    transaction: &mut PgConnection,
    number: i64,
) -> Result<Result<(Destination, AnsweredComment), NotWritten>, sqlx::Error> {
    let Some((post, above)) = place_of(transaction, number).await? else {
        return Ok(Err(NotWritten::NoComment));
    };
    let under_the_post = match lock_open_post(transaction, post).await? {
        Ok(destination) => destination,
        Err(refused) => return Ok(Err(refused)),
    };
    let Some(answered) = lock_comments(transaction, number, above).await? else {
        return Ok(Err(NotWritten::NoComment));
    };
    if let Err(refused) = answered.judge_open() {
        return Ok(Err(refused.into()));
    }
    let place = ReplyPlace {
        hangs_under: answered.hangs_under(),
        sent_to: number,
    };
    let destination = Destination {
        reply: Some(place),
        ..under_the_post
    };
    Ok(Ok((destination, answered)))
}

/// How many **Replies** hang under the **Comment** numbered `number`, **Hidden** ones counted.
///
/// Called once the lock on that **Comment** is had, so its statement sees the **Reply** another
/// write stored while this one waited.
async fn count_replies(transaction: &mut PgConnection, number: i64) -> Result<usize, sqlx::Error> {
    let replies = sqlx::query_scalar!(
        r#"SELECT count(*) AS "replies!" FROM comments
           WHERE replies_to = (SELECT id FROM comments WHERE number = $1)"#,
        number,
    )
    .fetch_one(transaction)
    .await?;
    Ok(usize::try_from(replies).unwrap_or(usize::MAX))
}

/// The **Post** of the row numbered `number` and the number of the **Comment** above it, if it is
/// a **Reply**, or `None` when there is no such row. Neither ever changes, so they are read with
/// no lock, to know what to lock and in which order.
pub(super) async fn place_of(
    transaction: &mut PgConnection,
    number: i64,
) -> Result<Option<(PostNumber, Option<i64>)>, sqlx::Error> {
    let found = sqlx::query!(
        r#"SELECT (SELECT number FROM problems WHERE id = comments.problem_id) AS "problem?",
                  (SELECT number FROM solutions WHERE id = comments.solution_id) AS "solution?",
                  (SELECT number FROM comments AS above
                    WHERE above.id = comments.replies_to) AS "above?"
           FROM comments WHERE number = $1"#,
        number,
    )
    .fetch_optional(transaction)
    .await?;
    Ok(found.and_then(|row| Some((post_numbered(row.problem, row.solution)?, row.above))))
}

/// The **Post** of a row of `comments`, from the number of its **Problem** and that of its
/// **Solution**: exactly one of the two is there, as the table's check asks.
pub(super) fn post_numbered(problem: Option<i64>, solution: Option<i64>) -> Option<PostNumber> {
    problem
        .map(PostNumber::problem)
        .or(solution.map(PostNumber::solution))
}

/// Locks the row numbered `number` and the one `above` it, if there is one, until the transaction
/// ends, and answers them as stored now, or `None` when either went meanwhile.
async fn lock_comments(
    transaction: &mut PgConnection,
    number: i64,
    above: Option<i64>,
) -> Result<Option<AnsweredComment>, sqlx::Error> {
    // By ascending number, which puts a Comment before its Replies. The lock on the Comment above
    // makes its Replies wait for each other, so two at once cannot pass the cap, and makes a hide
    // or a removal of either row wait for this Reply.
    let rows = sqlx::query!(
        r#"SELECT number, text IS NULL AS "placeholder!", hidden_at IS NOT NULL AS "hidden!"
           FROM comments WHERE number = $1 OR number = $2
           ORDER BY number FOR UPDATE"#,
        number,
        above,
    )
    .fetch_all(transaction)
    .await?;
    let stored = |number: i64| {
        rows.iter()
            .find(|row| row.number == number)
            .map(|row| StoredComment {
                number,
                state: match (row.placeholder, row.hidden) {
                    (true, _) => CommentState::Placeholder,
                    (false, true) => CommentState::Hidden,
                    (false, false) => CommentState::Shown,
                },
            })
    };
    let Some(comment) = stored(number) else {
        return Ok(None);
    };
    let Some(above) = above else {
        return Ok(Some(AnsweredComment {
            comment,
            above: None,
        }));
    };
    Ok(stored(above).map(|above| AnsweredComment {
        comment,
        above: Some(above),
    }))
}

/// The latest **Comment** `posted_by` wrote with the text of `comment` at `destination`, a
/// **Hidden** one included: a **Removed** one has no row, or one with no text (ADR 0022).
async fn earlier_comment(
    transaction: &mut PgConnection,
    comment: &NewComment,
    destination: Destination,
    posted_by: MemberId,
) -> Result<Option<EarlierComment>, sqlx::Error> {
    let (problem_id, solution_id) = destination.post_columns();
    // A row with a text has the time it was written, as the table's check asks.
    let earlier = sqlx::query!(
        r#"SELECT number, written_at AS "written_at!" FROM comments
           WHERE posted_by = $1 AND text = $2
             AND problem_id IS NOT DISTINCT FROM $3
             AND solution_id IS NOT DISTINCT FROM $4
             AND replies_to IS NOT DISTINCT FROM (SELECT id FROM comments WHERE number = $5)
           ORDER BY number DESC
           LIMIT 1"#,
        posted_by.as_uuid(),
        comment.text.as_str(),
        problem_id,
        solution_id,
        destination.hangs_under(),
    )
    .fetch_optional(transaction)
    .await?;
    Ok(earlier.map(|row| EarlierComment {
        comment: destination.holding(row.number),
        written_at: row.written_at,
    }))
}

/// When each **Comment** written after `after` was written, across the site and by the **Member**
/// `member_id`, **Hidden** ones and the records of **Removed** ones included (ADR 0019, ADR 0022).
/// A placeholder has no time of its own, so only its record counts.
async fn counted_comments(
    connection: &mut PgConnection,
    member_id: MemberId,
    after: OffsetDateTime,
) -> Result<CountedPosts, sqlx::Error> {
    let comments = sqlx::query!(
        r#"SELECT written_at AS "written_at!", posted_by FROM comments WHERE written_at > $1
           UNION ALL
           SELECT written_at, posted_by FROM removed_comments WHERE written_at > $1"#,
        after,
    )
    .fetch_all(connection)
    .await?;
    let member_id = member_id.as_uuid();
    Ok(CountedPosts {
        by_the_member: comments
            .iter()
            .filter(|comment| comment.posted_by == Some(member_id))
            .map(|comment| comment.written_at)
            .collect(),
        across_the_site: comments
            .into_iter()
            .map(|comment| comment.written_at)
            .collect(),
    })
}

/// Stores `comment` at `destination` and answers its number.
async fn insert(
    transaction: &mut PgConnection,
    comment: &NewComment,
    destination: Destination,
    posted_by: MemberId,
) -> Result<i64, sqlx::Error> {
    let (problem_id, solution_id) = destination.post_columns();
    sqlx::query_scalar!(
        "INSERT INTO comments
             (id, problem_id, solution_id, replies_to, text, posted_by, written_at)
         VALUES ($1, $2, $3, (SELECT id FROM comments WHERE number = $4), $5, $6, $7)
         RETURNING number",
        comment.id,
        problem_id,
        solution_id,
        destination.hangs_under(),
        comment.text.as_str(),
        posted_by.as_uuid(),
        comment.written_at,
    )
    .fetch_one(transaction)
    .await
}
