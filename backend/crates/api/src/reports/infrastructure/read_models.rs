use domain::problems::PostNumber;
use time::OffsetDateTime;

/// A **Report** as the Operator's list reads it: the columns of its row, with what it is
/// about, and no rule checked.
#[derive(Debug)]
pub struct ReportReadModel {
    /// When the site received it.
    pub received_at: OffsetDateTime,
    /// The number of the **Comment** it is about, a **Reply** or not; `None` for one about a post.
    pub comment: Option<i64>,
    /// The post it is about, or the one its **Comment** is under.
    pub post: PostNumber,
    /// That post's title: the **Problem's** title or the **Solution's** name, which the slug of its address is
    /// derived from.
    pub title: String,
    /// The reason's name, as the form posts it.
    pub reason: String,
    /// What the person explained; it may be empty.
    pub text: String,
    /// Where the Operator may reply, when the person gave an address.
    pub reply_address: Option<String>,
}
