use std::collections::HashMap;

use time::OffsetDateTime;
use uuid::Uuid;

use crate::problems::{AddressedOnCardReadModel, CategoryReadModel};

/// What its host said of a **Repository** a **Member** checked, as the second step finds
/// it: the columns of the check's row, with no rule checked.
#[derive(Debug)]
pub struct CheckedRepositoryReadModel {
    /// The domain name of the host, such as `github.com`.
    pub host: String,
    /// The host's numeric id for it.
    pub host_repository_id: i64,
    /// The canonical path the host answered.
    pub path: String,
    /// The SPDX id of the licence the host detected; `None` when it detected none.
    pub licence: Option<String>,
    /// When the check was asked for.
    pub checked_at: OffsetDateTime,
}

/// A **Solution** as a read query returns it: the columns of its row, with no rule checked. The
/// reads of one, of a **Problem's** and of a **Member's** share it; a **Problem's** is nobody's
/// read, so its `posted_by_me` and `hidden` are false whoever asks, and it sends neither, while
/// `may_withdraw` is that one's alone.
#[derive(Debug)]
pub struct SolutionReadModel {
    pub id: Uuid,
    /// The public number its address carries (ADR 0018).
    pub number: i64,
    pub name: String,
    pub description: String,
    /// The domain name of the host its **Repository** is on.
    pub host: String,
    /// The **Repository's** canonical path when it was posted.
    pub path: String,
    /// The SPDX id of the licence the host detected then; `None` when it detected none.
    pub licence: Option<String>,
    /// **Where to use it**; `None` when its poster gave nowhere.
    pub where_to_use: Option<String>,
    /// The **Username** of the **Member** it was posted by; `None` once they left the site
    /// (ADR 0017).
    pub posted_by: Option<String>,
    /// Whether the **Member** reading posted it; false for nobody.
    pub posted_by_me: bool,
    /// Whether a maintainer hid it, which only its poster's reads can show.
    pub hidden: bool,
    /// Whether the **Member** reading may withdraw that it addresses the **Problem** it is
    /// listed on; false in every other read.
    pub may_withdraw: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    /// When its poster last edited it; `None` when they never did.
    pub edited_at: Option<OffsetDateTime>,
}

/// How a **Solution** is filed; under nothing for one posted by the release before **Categories**.
#[derive(Debug, Default)]
pub struct SolutionFilingReadModel {
    /// Its **Categories**, in the list's order.
    pub categories: Vec<CategoryReadModel>,
    /// The display forms of its **Tags**, alphabetical by their folded form.
    pub tags: Vec<String>,
}

/// The **Votes** on a **Solution**; none for one nobody voted for.
#[derive(Debug, Default)]
pub struct SolutionVotesReadModel {
    /// How many it holds, a **Blocked** **Member's** included, counted from their rows.
    pub votes: i64,
    /// Whether the **Member** reading holds one of them; false for nobody.
    pub voted_by_me: bool,
}

/// What the cards of several **Solutions** show that their rows do not hold, each by the
/// Solution's id.
#[derive(Debug)]
pub struct SolutionCardsReadModel {
    /// The **Problems** each addresses. One that addresses none anyone sees is not a key.
    pub addressed: HashMap<Uuid, AddressedOnCardReadModel>,
    /// How each is filed. One under nothing is not a key.
    pub filed: HashMap<Uuid, SolutionFilingReadModel>,
    /// The **Votes** on each. One that holds none is not a key.
    pub voted: HashMap<Uuid, SolutionVotesReadModel>,
    /// How many **Comments** everyone sees under each. One with none is not a key.
    pub commented: HashMap<Uuid, i64>,
}

/// A **Solution** as the sitemap needs it: what its address is built from and when it last
/// changed.
#[derive(Debug)]
pub struct SolutionSitemapEntryReadModel {
    pub number: i64,
    /// The slug is derived from it; the sitemap shows no name.
    pub name: String,
    pub updated_at: OffsetDateTime,
}

/// How many **Solutions** anyone sees address a **Problem**.
#[derive(Debug)]
pub struct ProblemSolutionCountReadModel {
    /// The Problem they address.
    pub problem_id: Uuid,
    pub count: i64,
}

/// What a **Public page** counts of the **Solutions** a **Member** posted, across every page.
#[derive(Debug)]
pub struct PostedByMemberCountReadModel {
    /// How many of them the reader sees.
    pub total: i64,
    /// Whether any of those is **Hidden**, which only the **Member** they were posted by sees.
    pub any_hidden: bool,
}

/// The **Solution** a **Repository** being proposed already is, as the second step shows it.
#[derive(Debug)]
pub struct ProposedSolutionReadModel {
    /// The public number its address carries (ADR 0018).
    pub number: i64,
    pub name: String,
    pub description: String,
    /// Whether a maintainer hid it.
    pub hidden: bool,
    /// Whether it already addresses the **Problem** it is proposed for.
    pub addresses_it: bool,
}

/// What a search found.
#[derive(Debug)]
pub enum SolutionSearchReadModel {
    /// One page of the **Solutions** that hold every word, and how many there are across every
    /// page: none at all when nothing matched and nothing was left to compare for similar ones.
    Matched {
        solutions: Vec<SolutionReadModel>,
        total: i64,
    },
    /// Nothing matched: the Solutions similar to the words instead, most similar first, all on
    /// one page.
    Similar(Vec<SolutionReadModel>),
}

impl SolutionSearchReadModel {
    /// The Solutions found, matching or similar.
    pub fn solutions(&self) -> &[SolutionReadModel] {
        match self {
            Self::Matched { solutions, .. } | Self::Similar(solutions) => solutions,
        }
    }

    /// How many Solutions matched exactly, across every page.
    pub fn matched(&self) -> i64 {
        match self {
            Self::Matched { total, .. } => *total,
            Self::Similar(_) => 0,
        }
    }

    /// Whether nothing matched and the similar Solutions were looked for, found or not.
    pub fn fell_back(&self) -> bool {
        matches!(self, Self::Similar(_))
    }
}
