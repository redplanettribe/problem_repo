use domain::problems::{PostId, PostNumber};
use time::OffsetDateTime;
use uuid::Uuid;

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
    /// Whether that **Member** is the reader.
    pub posted_by_reader: bool,
    pub written_at: OffsetDateTime,
    /// When its **Member** last edited it; `None` when they never did.
    pub edited_at: Option<OffsetDateTime>,
    pub text: String,
    /// Whether it is **Hidden**, which only its own **Member** is shown.
    pub hidden: bool,
    /// `None` while it or its **Post** is **Hidden**, when nobody is told them.
    pub votes: Option<CommentVotesReadModel>,
}

/// The **Votes** on a **Comment** anyone can read.
#[derive(Debug)]
pub struct CommentVotesReadModel {
    /// How many it holds, a **Blocked** **Member's** included, counted from their rows.
    pub votes: i64,
    /// Whether the reader holds one of them; false for nobody.
    pub voted_by_reader: bool,
}

/// One place on a page of a thread, directly under the **Post**: a **Comment**, or the line in
/// the place of one, with the **Replies** under it that a reader is shown.
#[derive(Debug)]
pub struct ThreadPlaceReadModel {
    /// The number of the **Comment**, or the one the removed **Comment** had.
    pub number: i64,
    pub held: HeldInPlace,
    /// How many **Replies** are stored under it, those the reader is not shown counted too, as the cap
    /// on them counts (ADR 0029).
    pub stored_replies: i64,
    /// Those the reader is shown, oldest first.
    pub replies: Vec<CommentReadModel>,
}

/// What a place directly under the **Post** holds for the reader (ADR 0022).
#[derive(Debug)]
pub enum HeldInPlace {
    /// A **Comment** the reader is shown.
    Comment(CommentReadModel),
    /// The placeholder of a removed one, of which nothing else is stored.
    Removed,
    /// A **Hidden** one that is not the reader's, of which nothing else is read.
    Unavailable,
}

/// One **Comment**, a **Reply** or not, read by its number, with what finds its page.
#[derive(Debug)]
pub struct SingleCommentReadModel {
    pub id: Uuid,
    /// The **Post** it is under.
    pub post: PostNumber,
    /// The number of the **Comment** whose place decides the page: itself, or the one a
    /// **Reply** hangs under.
    pub directly_under_the_post: i64,
    /// Whether it is **Hidden**, or the one it hangs under is: its **Member** still reads it, and
    /// anyone a **Reply** in view under a **Hidden** one, but nobody answers either.
    pub hidden_or_under_hidden: bool,
    pub text: String,
}

/// A **Comment** as the **Member** it was posted by finds it on their own list, a **Reply** or not.
#[derive(Debug)]
pub struct OwnCommentReadModel {
    pub number: i64,
    /// The **Post** it is under, which the **Member** may not see any more.
    pub post: PostId,
    pub written_at: OffsetDateTime,
    pub text: String,
    /// Whether it is **Hidden** itself, whatever its **Post** is.
    pub hidden: bool,
    /// How many **Replies** under it the **Member** reads.
    pub reply_count: i64,
}

/// What a thread holds across every page.
#[derive(Debug)]
pub struct ThreadCountReadModel {
    /// How many places its pages are counted by: the **Comments** directly under the **Post** and
    /// the lines in the place of one, for the reader.
    pub places: i64,
    /// How many **Comments** there are, **Replies** included, as everyone sees them: neither a
    /// **Hidden** one, to its own **Member** either, nor a placeholder.
    pub comment_count: i64,
}

impl ThreadCountReadModel {
    /// How many pages of `per_page` places the thread has. One with no places has one, which is empty.
    pub fn pages_of(&self, per_page: i64) -> i64 {
        pages_of(self.places, per_page)
    }
}

/// How many pages of `per_page` a list of `total` has. An empty one has one, which is empty.
pub fn pages_of(total: i64, per_page: i64) -> i64 {
    (total.max(1) + per_page - 1) / per_page
}
