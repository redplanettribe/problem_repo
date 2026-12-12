//! The Problems' response DTOs. The slug and the excerpt are rules of the `domain` crate, applied
//! in each `From` here because a read skips the domain otherwise.

use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use domain::text;

use crate::problems::infrastructure::{ProblemReadModel, ProblemSitemapEntryReadModel};

/// A concrete need someone in the community has, in full, as its own page shows it.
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
    /// Where it occurs, in the words of the Member who posted it; null when they gave none.
    // Sent as null rather than left out, so the contract marks it required, as `posted_by`.
    #[schema(required = true)]
    pub place: Option<String>,
    /// The **Username** of the **Member** it was posted by, as they write it; null once they
    /// left the site (ADR 0017).
    #[schema(required = true)]
    pub posted_by: Option<String>,
    /// Whether a maintainer hid it. Only the Member it was posted by reads a **Hidden**
    /// Problem, so only they are ever sent `true`; why it was hidden is never sent.
    pub hidden: bool,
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
            number: problem.number,
            slug: text::slug(&problem.title),
            title: problem.title,
            excerpt: text::excerpt(&problem.description),
            description: problem.description,
            place: problem.place,
            posted_by: problem.posted_by,
            hidden: problem.hidden,
            created_at: problem.created_at,
            updated_at: problem.updated_at,
        }
    }
}

/// A Problem as the list shows it: the excerpt instead of the whole description, which only its
/// own page carries.
// Named `ProblemListItem` in the API contract, as `ProblemResponse` is named `Problem`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemListItem)]
pub struct ProblemListItemResponse {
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
    /// The start of the description read as one line: at most 280 characters, ending in "…"
    /// when anything was cut.
    pub excerpt: String,
    /// Where it occurs, in the words of the Member who posted it; null when they gave none.
    // Sent as null rather than left out, so the contract marks it required, as `posted_by`.
    #[schema(required = true)]
    pub place: Option<String>,
    /// The **Username** of the **Member** it was posted by, as they write it; null once they
    /// left the site (ADR 0017).
    #[schema(required = true)]
    pub posted_by: Option<String>,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<ProblemReadModel> for ProblemListItemResponse {
    fn from(problem: ProblemReadModel) -> Self {
        Self {
            id: problem.id,
            number: problem.number,
            slug: text::slug(&problem.title),
            title: problem.title,
            excerpt: text::excerpt(&problem.description),
            place: problem.place,
            posted_by: problem.posted_by,
            created_at: problem.created_at,
            updated_at: problem.updated_at,
        }
    }
}

/// What the sitemap lists for a Problem: what its address is built from, and when it last
/// changed.
// Named `ProblemSitemapEntry` in the API contract, as `ProblemResponse` is named `Problem`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemSitemapEntry)]
pub struct ProblemSitemapEntryResponse {
    /// The public number its address carries, from 1; never changed and never given to
    /// another Problem (ADR 0018).
    pub number: i64,
    /// The decorative part of its address, derived from the current title: lowercase `a` to
    /// `z`, `0` to `9` and hyphens, at most 60 characters, and empty when the title leaves
    /// nothing usable (ADR 0018).
    pub slug: String,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<ProblemSitemapEntryReadModel> for ProblemSitemapEntryResponse {
    fn from(problem: ProblemSitemapEntryReadModel) -> Self {
        Self {
            number: problem.number,
            slug: text::slug(&problem.title),
            updated_at: problem.updated_at,
        }
    }
}
