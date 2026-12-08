use time::OffsetDateTime;
use uuid::Uuid;

/// A Problem as the list query reads it, straight from its row.
#[derive(Debug)]
pub struct ProblemReadModel {
    pub id: Uuid,
    pub title: String,
    pub description: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}
