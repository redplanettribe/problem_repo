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

/// A Problem as the sitemap needs it: what its address is built from and when it last changed.
#[derive(Debug)]
pub struct ProblemSitemapEntryReadModel {
    pub number: i64,
    /// The slug is derived from it; the sitemap shows no title.
    pub title: String,
    pub updated_at: OffsetDateTime,
}
