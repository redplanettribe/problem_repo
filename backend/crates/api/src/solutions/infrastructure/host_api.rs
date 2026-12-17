//! What differs between the APIs of the three hosts: where each answers, how it is asked for a
//! **Repository**, and how its answer is read.

use domain::solutions::application::PublicRepository;
use domain::solutions::{RepositoryAddress, RepositoryHost};
use serde_json::Value;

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
    /// There is none, or it is not public: most answers to a stranger do not tell which.
    NotPublic,
}

/// Reads the `body` `host` answered with. `None` when it is not what the host's API documents,
/// or does not say whether the **Repository** is public.
pub fn read(host: RepositoryHost, body: &[u8]) -> Option<Description> {
    let body: Value = serde_json::from_slice(body).ok()?;
    let is_public = match host {
        RepositoryHost::GitHub => !body["private"].as_bool()?,
        // The others are `private`, and `internal`: shown to whoever is logged in.
        RepositoryHost::GitLab => body["visibility"].as_str()? == "public",
        // `internal` is shown to whoever is logged in too, though not `private`.
        RepositoryHost::Codeberg => !body["private"].as_bool()? && !body["internal"].as_bool()?,
    };
    if !is_public {
        return Some(Description::NotPublic);
    }
    let path = match host {
        RepositoryHost::GitHub | RepositoryHost::Codeberg => &body["full_name"],
        RepositoryHost::GitLab => &body["path_with_namespace"],
    };
    Some(Description::Public(PublicRepository {
        host,
        host_repository_id: body["id"].as_i64()?,
        path: path
            .as_str()
            .filter(|path| is_canonical(host, path))?
            .to_owned(),
        licence: licence(host, &body).map(str::to_owned),
    }))
}

/// The SPDX id of the licence `host` detected, which Codeberg's answer never has.
fn licence(host: RepositoryHost, body: &Value) -> Option<&str> {
    match host {
        RepositoryHost::GitHub => body["license"]["spdx_id"]
            .as_str()
            .filter(|id| *id != NO_ASSERTION),
        RepositoryHost::GitLab => {
            let key = body["license"]["key"].as_str()?;
            GITLAB_LICENCES
                .into_iter()
                .find(|id| id.eq_ignore_ascii_case(key))
        }
        RepositoryHost::Codeberg => None,
    }
}

/// Whether `path` is one a **Repository** on `host` may have: it becomes a link on the site, so
/// the host's answer is held to the pattern a typed address is.
fn is_canonical(host: RepositoryHost, path: &str) -> bool {
    RepositoryAddress::new(&format!("{}/{path}", host.domain_name()))
        .is_ok_and(|address| address.path() == path)
}
