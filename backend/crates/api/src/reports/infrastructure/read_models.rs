use domain::problems::PostKind;
use time::OffsetDateTime;

/// A **Report** as the Operator's list reads it: the columns of its row, with which post it is
/// about, and no rule checked.
#[derive(Debug)]
pub struct ReportReadModel {
    /// When the site received it.
    pub received_at: OffsetDateTime,
    /// Which kind of post it is about.
    pub kind: PostKind,
    /// The post's public number among those of its kind (ADR 0018).
    pub number: i64,
    /// The **Problem's** title or the **Solution's** name, which the slug of its address is
    /// derived from.
    pub title: String,
    /// The reason's name, as the form posts it.
    pub reason: String,
    /// What the person explained; it may be empty.
    pub text: String,
    /// Where the Operator may reply, when the person gave an address.
    pub reply_address: Option<String>,
}
