use time::OffsetDateTime;
use uuid::Uuid;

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
/// reads of one and of a **Problem's** share it; the latter is nobody's read, so its
/// `posted_by_me` and `hidden` are false whoever asks, and it sends neither, while `may_withdraw`
/// is the latter's alone.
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
    /// Whether a maintainer hid it, which only its poster's read of it can show.
    pub hidden: bool,
    /// Whether the **Member** reading may withdraw that it addresses the **Problem** it is
    /// listed on; false in the read of one.
    pub may_withdraw: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    /// When its poster last edited it; `None` when they never did.
    pub edited_at: Option<OffsetDateTime>,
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
