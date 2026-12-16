//! What differs between the APIs of the three hosts: where each answers, how it is asked for a
//! **Repository**, and how its answer is read.

use domain::solutions::application::PublicRepository;
use domain::solutions::{RepositoryAddress, RepositoryHost};
use serde::Deserialize;

/// What GitHub says in place of an SPDX id for a licence it cannot tell.
const NO_ASSERTION: &str = "NOASSERTION";

/// The licences GitLab.com detects, by their SPDX ids. Its key for each is the id in lower
/// case; its key for one it cannot tell, `other`, is the key of none of these.
const GITLAB_LICENCES: [&str; 47] = [
    "0BSD",
    "AFL-3.0",
    "AGPL-3.0",
    "Apache-2.0",
    "Artistic-2.0",
    "BlueOak-1.0.0",
    "BSD-2-Clause",
    "BSD-2-Clause-Patent",
    "BSD-3-Clause",
    "BSD-3-Clause-Clear",
    "BSD-4-Clause",
    "BSL-1.0",
    "CC-BY-4.0",
    "CC-BY-SA-4.0",
    "CC0-1.0",
    "CECILL-2.1",
    "CERN-OHL-P-2.0",
    "CERN-OHL-S-2.0",
    "CERN-OHL-W-2.0",
    "ECL-2.0",
    "EPL-1.0",
    "EPL-2.0",
    "EUPL-1.1",
    "EUPL-1.2",
    "GFDL-1.3",
    "GPL-2.0",
    "GPL-3.0",
    "ISC",
    "LGPL-2.1",
    "LGPL-3.0",
    "LPPL-1.3c",
    "MIT",
    "MIT-0",
    "MPL-2.0",
    "MS-PL",
    "MS-RL",
    "MulanPSL-2.0",
    "NCSA",
    "ODbL-1.0",
    "OFL-1.1",
    "OSL-3.0",
    "PostgreSQL",
    "Unlicense",
    "UPL-1.0",
    "Vim",
    "WTFPL",
    "Zlib",
];

/// The scheme and host `host`'s API answers at, the only one a request for it ever goes to.
pub const fn origin(host: RepositoryHost) -> &'static str {
    match host {
        RepositoryHost::GitHub => "https://api.github.com",
        RepositoryHost::GitLab => "https://gitlab.com",
        RepositoryHost::Codeberg => "https://codeberg.org",
    }
}

/// The path and query that ask the host of `address` for the **Repository** there.
///
/// A [`RepositoryAddress`] holds no character that a URL would need escaped but the slash,
/// which GitLab.com takes escaped, since it reads the whole path as one name.
pub fn path_and_query(address: &RepositoryAddress) -> String {
    let path = address.path();
    match address.host() {
        RepositoryHost::GitHub => format!("/repos/{path}"),
        RepositoryHost::GitLab => {
            format!("/api/v4/projects/{}?license=true", path.replace('/', "%2F"))
        }
        RepositoryHost::Codeberg => format!("/api/v1/repos/{path}"),
    }
}

/// What a host's answer says of a **Repository**.
#[derive(Debug, PartialEq, Eq)]
pub enum Description {
    Public(PublicRepository),
    /// The host says it is not public, which it seldom tells a stranger.
    NotPublic,
}

/// Reads the `body` `host` answered with. `None` when it is not what the host's API documents,
/// or does not say whether the **Repository** is public.
pub fn read(host: RepositoryHost, body: &[u8]) -> Option<Description> {
    let described = match host {
        RepositoryHost::GitHub => serde_json::from_slice::<GitHubRepository>(body)
            .ok()?
            .into(),
        RepositoryHost::GitLab => serde_json::from_slice::<GitLabProject>(body).ok()?.into(),
        RepositoryHost::Codeberg => serde_json::from_slice::<CodebergRepository>(body)
            .ok()?
            .into(),
    };
    let Described {
        is_public,
        id,
        path,
        licence,
    } = described;
    if !is_public {
        return Some(Description::NotPublic);
    }
    if !is_canonical(host, &path) {
        return None;
    }
    Some(Description::Public(PublicRepository {
        host,
        host_repository_id: id,
        path,
        licence,
    }))
}

/// Whether `path` is one a **Repository** on `host` may have: it becomes a link on the site, so
/// the host's answer is held to the pattern a typed address is.
fn is_canonical(host: RepositoryHost, path: &str) -> bool {
    RepositoryAddress::new(&format!("{}/{path}", host.domain_name()))
        .is_ok_and(|address| address.path() == path)
}

/// What the three answers say alike.
struct Described {
    is_public: bool,
    id: i64,
    path: String,
    licence: Option<String>,
}

#[derive(Deserialize)]
struct GitHubRepository {
    id: i64,
    full_name: String,
    private: bool,
    license: Option<GitHubLicence>,
}

#[derive(Deserialize)]
struct GitHubLicence {
    spdx_id: Option<String>,
}

impl From<GitHubRepository> for Described {
    fn from(repository: GitHubRepository) -> Self {
        Self {
            is_public: !repository.private,
            id: repository.id,
            path: repository.full_name,
            licence: repository
                .license
                .and_then(|licence| licence.spdx_id)
                .filter(|id| id != NO_ASSERTION),
        }
    }
}

#[derive(Deserialize)]
struct GitLabProject {
    id: i64,
    path_with_namespace: String,
    /// `public`, `internal` (to whoever is logged in) or `private`.
    visibility: String,
    license: Option<GitLabLicence>,
}

#[derive(Deserialize)]
struct GitLabLicence {
    key: String,
}

impl From<GitLabProject> for Described {
    fn from(project: GitLabProject) -> Self {
        Self {
            is_public: project.visibility == "public",
            id: project.id,
            path: project.path_with_namespace,
            licence: project
                .license
                .and_then(|licence| spdx_id_of_gitlab_key(&licence.key))
                .map(str::to_owned),
        }
    }
}

fn spdx_id_of_gitlab_key(key: &str) -> Option<&'static str> {
    GITLAB_LICENCES
        .into_iter()
        .find(|id| id.eq_ignore_ascii_case(key))
}

/// Codeberg's answer has no licence in it.
#[derive(Deserialize)]
struct CodebergRepository {
    id: i64,
    full_name: String,
    private: bool,
    /// Shown only to whoever is logged in, though not `private`.
    internal: bool,
}

impl From<CodebergRepository> for Described {
    fn from(repository: CodebergRepository) -> Self {
        Self {
            is_public: !repository.private && !repository.internal,
            id: repository.id,
            path: repository.full_name,
            licence: None,
        }
    }
}
