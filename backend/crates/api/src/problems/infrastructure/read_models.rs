use time::OffsetDateTime;
use uuid::Uuid;

/// A Problem as a read query returns it: the columns of its row, with no rule checked.
#[derive(Debug)]
pub struct ProblemReadModel {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}
