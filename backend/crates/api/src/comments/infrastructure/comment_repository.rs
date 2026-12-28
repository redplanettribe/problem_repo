use domain::comments::application::{
    CommentRepository, NewComment, NotWritten, ReplyPlace, SentTo, WrittenComment,
};
use domain::comments::{AnsweredComment, CommentState, StoredComment};
use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::{PostKind, PostNumber};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

/// The **Comments** in Postgres, those under a **Problem** and those under a **Solution** in one
/// table, for the writes a use case makes. It reads `problems` and `solutions` directly, not
/// through `visible_problems!` and `visible_solutions!`, since a **Hidden** **Post** is one it
/// must find to refuse it.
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
    ) -> Result<Result<WrittenComment, NotWritten>, RepositoryError> {
        let write = async {
            let mut transaction = self.pool.begin().await?;
            // The Member, then the Post, then the Comments by ascending number: the one order
            // every write on Comments takes, so that no two wait for each other (spec #480).
            if !lock_member(&mut transaction, posted_by).await? {
                return Ok(Err(NotWritten::NoMember));
            }
            let judged = match sent_to {
                SentTo::Post(post) => lock_open_post(&mut transaction, post).await?,
                SentTo::Comment(number) => lock_answered(&mut transaction, number).await?,
            };
            let destination = match judged {
                Ok(destination) => destination,
                Err(refused) => return Ok(Err(refused)),
            };
            let number = insert(&mut transaction, comment, destination, posted_by).await?;
            transaction.commit().await?;
            Ok(Ok(WrittenComment {
                number,
                post: destination.post,
                reply: destination.reply,
            }))
        };
        write.await.map_err(|error: sqlx::Error| {
            tracing::error!(%error, "cannot write the Comment");
            RepositoryError
        })
    }
}

/// Locks the row of the **Member** `member_id` until the transaction ends, and answers whether
/// they are still on the site.
///
/// No stronger, so a row that only names the Member may be stored meanwhile: a maintainer
/// removing a **Post** locks it, then stores a record naming its poster, who may be writing a
/// **Comment** under it, and each would wait for the other.
async fn lock_member(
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

/// Where a **Comment** goes, once it is judged and what it hangs from is locked.
#[derive(Clone, Copy)]
struct Destination {
    post: PostNumber,
    /// The id of `post` among the **Posts** of its kind.
    post_id: Uuid,
    /// Where it hangs when it is a **Reply**.
    reply: Option<ReplyPlace>,
}

/// A **Post** as a **Comment** is judged against it.
struct FoundPost {
    id: Uuid,
    hidden: bool,
}

/// Locks `post` until the transaction ends and answers the place directly under it, if it is there
/// and not **Hidden**.
async fn lock_open_post(
    transaction: &mut PgConnection,
    post: PostNumber,
) -> Result<Result<Destination, NotWritten>, sqlx::Error> {
    // Shared, so two Comments under one Post do not wait for each other, while a hide or a
    // removal of the Post waits for both.
    let found = match post.kind {
        PostKind::Problem => {
            sqlx::query_as!(
                FoundPost,
                r#"SELECT id, hidden_at IS NOT NULL AS "hidden!" FROM problems
                   WHERE number = $1 FOR SHARE"#,
                post.number,
            )
            .fetch_optional(transaction)
            .await?
        }
        PostKind::Solution => {
            sqlx::query_as!(
                FoundPost,
                r#"SELECT id, hidden_at IS NOT NULL AS "hidden!" FROM solutions
                   WHERE number = $1 FOR SHARE"#,
                post.number,
            )
            .fetch_optional(transaction)
            .await?
        }
    };
    Ok(match found {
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
/// above it, until the transaction ends, and answers where a **Reply** to it goes, if it takes one.
async fn lock_answered(
    transaction: &mut PgConnection,
    number: i64,
) -> Result<Result<Destination, NotWritten>, sqlx::Error> {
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
    let hangs_under = answered.hangs_under();
    // Counted by a statement that starts once the lock is had, so it sees the Reply another
    // write stored while this one waited for it.
    let replies = sqlx::query_scalar!(
        r#"SELECT count(*) AS "replies!" FROM comments
           WHERE replies_to = (SELECT id FROM comments WHERE number = $1)"#,
        hangs_under,
    )
    .fetch_one(transaction)
    .await?;
    let place = ReplyPlace {
        hangs_under,
        sent_to: number,
    };
    Ok(answered
        .judge(usize::try_from(replies).unwrap_or(usize::MAX))
        .map(|()| Destination {
            reply: Some(place),
            ..under_the_post
        })
        .map_err(NotWritten::from))
}

/// The **Post** of the row numbered `number` and the number of the **Comment** above it, if it is
/// a **Reply**, or `None` when there is no such row. Neither ever changes, so they are read with
/// no lock, to know what to lock and in which order.
async fn place_of(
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
    // Exactly one of the two is there, as the table's check asks.
    Ok(found.and_then(|row| {
        let problem = row.problem.map(PostNumber::problem);
        let post = problem.or(row.solution.map(PostNumber::solution))?;
        Some((post, row.above))
    }))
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

/// Stores `comment` at `destination` and answers its number.
async fn insert(
    transaction: &mut PgConnection,
    comment: &NewComment,
    destination: Destination,
    posted_by: MemberId,
) -> Result<i64, sqlx::Error> {
    // Exactly one of the two columns names the Post, as the table's check asks.
    let (problem_id, solution_id) = match destination.post.kind {
        PostKind::Problem => (Some(destination.post_id), None),
        PostKind::Solution => (None, Some(destination.post_id)),
    };
    sqlx::query_scalar!(
        "INSERT INTO comments
             (id, problem_id, solution_id, replies_to, text, posted_by, written_at)
         VALUES ($1, $2, $3, (SELECT id FROM comments WHERE number = $4), $5, $6, $7)
         RETURNING number",
        comment.id,
        problem_id,
        solution_id,
        destination.reply.map(|place| place.hangs_under),
        comment.text.as_str(),
        posted_by.as_uuid(),
        comment.written_at,
    )
    .fetch_one(transaction)
    .await
}
