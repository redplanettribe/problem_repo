use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::problems::infrastructure::ProblemReadModel;

/// A concrete need someone in the community has.
// Named `Problem` in the API contract; the suffix keeps it apart from the domain entity here.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Problem)]
pub struct ProblemResponse {
    /// A UUIDv7, so ids sort by creation time.
    pub id: Uuid,
    pub title: String,
    pub description: String,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<ProblemReadModel> for ProblemResponse {
    fn from(problem: ProblemReadModel) -> Self {
        Self {
            id: problem.id,
            title: problem.title,
            description: problem.description,
            created_at: problem.created_at,
            updated_at: problem.updated_at,
        }
    }
}
