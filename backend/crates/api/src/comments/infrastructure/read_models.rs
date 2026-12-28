use domain::problems::PostNumber;
use time::OffsetDateTime;
use uuid::Uuid;

/// A **Comment** as a read query returns it, a **Reply** or not: the columns of its row, with no
/// rule checked.
#[derive(Debug)]
pub struct CommentReadModel {
    pub id: Uuid,
    /// Its public number, one sequence for the whole site (ADR 0029).
    pub number: i64,
    /// The id of the **Comment** a **Reply** hangs under; `None` for one directly under its
    /// **Post**.
    pub replies_to: Option<Uuid>,
    /// The **Username** of the **Member** it was posted by; `None` once they left the site
    /// (ADR 0017).
    pub posted_by: Option<String>,
    /// The key of that **Member's** **Avatar**; `None` when they have none or left the site.
    pub avatar_key: Option<String>,
    pub written_at: OffsetDateTime,
    /// When its **Member** last edited it; `None` when they never did.
    pub edited_at: Option<OffsetDateTime>,
    pub text: String,
    /// How many **Replies** are stored under it, those no reader is shown counted too, as the cap
    /// on them counts (ADR 0029). Always 0 for a **Reply**.
    pub stored_replies: i64,
}

/// A **Comment** directly under a **Post**, with the **Replies** under it that a reader is shown.
#[derive(Debug)]
pub struct ThreadCommentReadModel {
    pub comment: CommentReadModel,
    /// Every one of them, oldest first.
    pub replies: Vec<CommentReadModel>,
}

/// One **Comment**, a **Reply** or not, read by its number, with what finds its page.
#[derive(Debug)]
pub struct SingleCommentReadModel {
    /// The **Post** it is under.
    pub post: PostNumber,
    /// The number of the **Comment** whose place decides the page: itself, or the one a
    /// **Reply** hangs under.
    pub directly_under_the_post: i64,
    pub text: String,
}

/// What a thread holds across every page.
#[derive(Debug)]
pub struct ThreadCountReadModel {
    /// How many **Comments** are directly under the **Post**, which its pages are counted by.
    pub directly_under_the_post: i64,
    /// How many **Comments** there are, **Replies** included.
    pub comment_count: i64,
}
