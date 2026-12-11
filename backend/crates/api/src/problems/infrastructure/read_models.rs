use time::OffsetDateTime;
use uuid::Uuid;

/// A Problem as a read query returns it: the columns of its row, with no rule checked.
#[derive(Debug)]
pub struct ProblemReadModel {
    pub id: Uuid,
    /// The public number its address carries (ADR 0018).
    pub number: i64,
    pub title: String,
    pub description: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}
