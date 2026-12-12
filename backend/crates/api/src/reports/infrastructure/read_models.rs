use time::OffsetDateTime;

/// A **Report** as the Operator's list reads it: the columns of its row and the number of the
/// **Problem** it is about, with no rule checked.
#[derive(Debug)]
pub struct ReportReadModel {
    pub received_at: OffsetDateTime,
    /// The public number of the **Problem** (ADR 0018).
    pub problem_number: i64,
    /// The reason's name, as the form posts it.
    pub reason: String,
    pub text: String,
    pub reply_address: Option<String>,
}
