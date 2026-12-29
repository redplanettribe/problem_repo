use time::OffsetDateTime;
use uuid::Uuid;

/// A Problem as a read query returns it: the columns of its row, with no rule checked. The list
/// and the read of one share it, so the list reads `posted_by_me` and `edited_at` too, which
/// only the read of one sends.
#[derive(Debug)]
pub struct ProblemReadModel {
    pub id: Uuid,
    /// The public number its address carries (ADR 0018).
    pub number: i64,
    pub title: String,
    pub description: String,
    /// Where it occurs, in the words of the Member who posted it; `None` when they gave none.
    pub place: Option<String>,
    /// The **Username** of the **Member** it was posted by; `None` once they left the site
    /// (ADR 0017).
    pub posted_by: Option<String>,
    /// Whether the **Member** reading posted it; false for nobody, and for everyone once its
    /// poster left the site.
    pub posted_by_me: bool,
    /// Whether a maintainer hid it, which only its poster's read of it can show; never true in
    /// the list. Why it was hidden is never read.
    pub hidden: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    /// When its poster last edited it; `None` when they never did.
    pub edited_at: Option<OffsetDateTime>,
    /// How many **Votes** it holds, a **Blocked** **Member's** included, counted from their rows.
    pub votes: i64,
    /// Whether the **Member** reading holds one of them; false for nobody.
    pub voted_by_me: bool,
}

/// A Problem as the page of a **Solution** that addresses it lists it.
#[derive(Debug)]
pub struct AddressedProblemReadModel {
    /// The public number its address carries (ADR 0018).
    pub number: i64,
    pub title: String,
    /// How many **Votes** it holds, counted as [`ProblemReadModel::votes`] are.
    pub votes: i64,
}

/// What the card of a **Solution** says of the Problems it addresses: how many anyone sees, and
/// the first of them.
#[derive(Debug)]
pub struct AddressedOnCardReadModel {
    /// The Solution that addresses them.
    pub solution_id: Uuid,
    /// How many of them anyone sees, at least one: the Solution of none has no such row.
    pub count: i64,
    /// The public number of the one it was said to address first.
    pub first_number: i64,
    /// That one's title.
    pub first_title: String,
}

/// A **Category**, as the lists of them and the reads of a Problem and a Solution show it.
#[derive(Debug, Clone)]
pub struct CategoryReadModel {
    /// What names it in an address; never changed.
    pub slug: String,
    /// Its Spanish name, which may change.
    pub name: String,
}

/// A **Category** a Problem is filed under, as the reads of several Problems at once find it.
#[derive(Debug)]
pub struct FiledCategoryReadModel {
    /// The Problem filed under it.
    pub problem_id: Uuid,
    /// What names it in an address; never changed.
    pub slug: String,
    /// Its Spanish name, which may change.
    pub name: String,
}

/// A Problem as the sitemap needs it: what its address is built from and when it last changed.
#[derive(Debug)]
pub struct ProblemSitemapEntryReadModel {
    pub number: i64,
    /// The slug is derived from it; the sitemap shows no title.
    pub title: String,
    pub updated_at: OffsetDateTime,
}

/// What a **Public page** counts of the Problems a Member posted, across every page.
#[derive(Debug)]
pub struct PostedByMemberCountReadModel {
    /// How many of them the reader sees.
    pub total: i64,
    /// Whether any of those is **Hidden**, which only the Member they were posted by sees.
    pub any_hidden: bool,
}

/// What names a **Post** of either kind to a reader who sees it, for what is read beside it.
#[derive(Debug)]
pub struct PostTitleReadModel {
    pub id: Uuid,
    pub number: i64,
    /// The title of a **Problem** or the name of a **Solution**.
    pub title: String,
    /// Whether it is **Hidden**, which only the **Member** it was **posted by** sees.
    pub hidden: bool,
}

/// What a search found.
#[derive(Debug)]
pub enum ProblemSearchReadModel {
    /// One page of the Problems that match, best first, and how many match across every page;
    /// none at all when nothing matched and nothing was left to compare for similar ones.
    Matched {
        problems: Vec<ProblemReadModel>,
        total: i64,
    },
    /// Nothing matched: the Problems similar to the words instead, most similar first, at most
    /// one page of them and perhaps none.
    Similar(Vec<ProblemReadModel>),
}

impl ProblemSearchReadModel {
    /// The Problems found, matching or similar.
    pub fn problems(&self) -> &[ProblemReadModel] {
        match self {
            Self::Matched { problems, .. } | Self::Similar(problems) => problems,
        }
    }

    /// How many Problems matched exactly across every page: 0 when it fell back.
    pub fn matched(&self) -> i64 {
        match self {
            Self::Matched { total, .. } => *total,
            Self::Similar(_) => 0,
        }
    }

    /// Whether nothing matched and the similar Problems were looked for, found or not.
    pub fn fell_back(&self) -> bool {
        matches!(self, Self::Similar(_))
    }
}
