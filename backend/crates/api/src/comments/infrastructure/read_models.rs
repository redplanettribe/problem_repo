use domain::problems::PostNumber;
use time::OffsetDateTime;

/// A **Comment** as a read query returns it, a **Reply** or not: the columns of its row, with no
/// rule checked.
#[derive(Debug)]
pub struct CommentReadModel {
    /// Its public number, one sequence for the whole site (ADR 0029).
    pub number: i64,
    /// The **Username** of the **Member** it was posted by; `None` once they left the site
    /// (ADR 0017).
    pub posted_by: Option<String>,
    /// The key of that **Member's** **Avatar**; `None` when they have none or left the site.
    pub avatar_key: Option<String>,
    pub written_at: OffsetDateTime,
    /// When its **Member** last edited it; `None` when they never did.
    pub edited_at: Option<OffsetDateTime>,
    pub text: String,
}

/// One place on a page of a thread, directly under the **Post**: a **Comment**, or the placeholder a
/// removed one left, with the **Replies** under it that a reader is shown.
#[derive(Debug)]
pub struct ThreadPlaceReadModel {
    /// The number of the **Comment**, or the one the removed **Comment** had.
    pub number: i64,
    /// The **Comment**; `None` for a placeholder, of which nothing else is stored (ADR 0022).
    pub comment: Option<CommentReadModel>,
    /// How many **Replies** are stored under it, those no reader is shown counted too, as the cap
    /// on them counts (ADR 0029).
    pub stored_replies: i64,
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
    /// How many places its pages are counted by: the **Comments** directly under the **Post** and
    /// the placeholders.
    pub places: i64,
    /// How many **Comments** there are, **Replies** included and placeholders not.
    pub comment_count: i64,
}
