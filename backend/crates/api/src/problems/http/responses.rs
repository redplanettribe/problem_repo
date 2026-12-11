use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use domain::text;

use crate::problems::infrastructure::ProblemReadModel;

/// A concrete need someone in the community has.
// Named `Problem` in the API contract; the suffix keeps it apart from the domain entity here.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Problem)]
pub struct ProblemResponse {
    /// A UUIDv7, so ids sort by creation time.
    pub id: Uuid,
    /// The public number its address carries, from 1; never changed and never given to
    /// another Problem (ADR 0018).
    pub number: i64,
    pub title: String,
    /// The decorative part of its address, derived from the current title: lowercase `a` to
    /// `z`, `0` to `9` and hyphens, at most 60 characters, and empty when the title leaves
    /// nothing usable (ADR 0018).
    pub slug: String,
    /// The whole text, line breaks included.
    pub description: String,
    /// The start of the description read as one line: at most 280 characters, ending in "…"
    /// when anything was cut.
    pub excerpt: String,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

// The slug and the excerpt are rules of the `domain` crate, applied here because a read skips
// the domain otherwise.
impl From<ProblemReadModel> for ProblemResponse {
    fn from(problem: ProblemReadModel) -> Self {
        Self {
            id: problem.id,
            number: problem.number,
            slug: text::slug(&problem.title),
            title: problem.title,
            excerpt: text::excerpt(&problem.description),
            description: problem.description,
            created_at: problem.created_at,
            updated_at: problem.updated_at,
        }
    }
}
