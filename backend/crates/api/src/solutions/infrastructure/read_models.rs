/// What its host said of a **Repository** a **Member** checked, as the read of step two finds
/// it: the columns of the check's row, with no rule checked.
#[derive(Debug)]
pub struct CheckedRepositoryReadModel {
    /// The domain name of the host, such as `github.com`.
    pub host: String,
    /// The canonical path the host answered.
    pub path: String,
    /// The SPDX id of the licence the host detected; `None` when it detected none.
    pub licence: Option<String>,
}
