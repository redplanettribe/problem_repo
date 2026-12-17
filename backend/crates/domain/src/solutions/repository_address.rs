/// What a person typed is not the address of a **Repository** on an accepted host.
///
/// Another host, an SSH address and text that is no address at all are refused alike: the
/// answer to each is which three hosts are accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not the address of a Repository on GitHub, GitLab.com or Codeberg")]
pub struct InvalidRepositoryAddress;

/// The most characters a **Repository's** path may have: the longest name GitLab.com accepts,
/// far past any real path, so that no request to a host grows with what was typed.
const MAX_PATH_CHARACTERS: usize = 255;

/// A host whose **Repositories** are accepted (ADR 0025).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepositoryHost {
    /// GitHub.
    GitHub,
    /// GitLab.com, and no other GitLab.
    GitLab,
    /// Codeberg.
    Codeberg,
}

impl RepositoryHost {
    const ALL: [Self; 3] = [Self::GitHub, Self::GitLab, Self::Codeberg];

    /// The domain name of the host, as its **Repositories'** addresses carry it.
    #[must_use]
    pub const fn domain_name(self) -> &'static str {
        match self {
            Self::GitHub => "github.com",
            Self::GitLab => "gitlab.com",
            Self::Codeberg => "codeberg.org",
        }
    }

    /// The host named `typed`, in any capitals and with or without `www.`.
    ///
    /// Compared for equality, never by suffix, so a look-alike, a user name or a port before or
    /// after the name is another host.
    fn named(typed: &str) -> Option<Self> {
        let lowercased = typed.to_ascii_lowercase();
        let name = lowercased.strip_prefix("www.").unwrap_or(&lowercased);
        Self::ALL
            .into_iter()
            .find(|host| host.domain_name() == name)
    }
}

/// Where a **Repository** is, read from the address a **Member** typed: its host and its path
/// there, and nothing else of what was typed.
///
/// It says nothing of whether the **Repository** exists. Nor is it the **Repository's**
/// identity, which is the numeric id its host answers (ADR 0025): two addresses may lead to one
/// **Repository** after a rename, or when they differ in capitals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryAddress {
    host: RepositoryHost,
    path: String,
}

impl RepositoryAddress {
    /// The address a person `typed`, or pasted as their browser has it.
    ///
    /// The scheme may be `http`, `https` or missing, and `www.`, a trailing slash, `.git`, a
    /// query and a fragment are dropped. So is the page inside the **Repository**: on GitHub
    /// and Codeberg everything after `owner/name`, and on GitLab.com, where subgroups make a
    /// path of any depth, everything from `/-/`.
    ///
    /// # Errors
    ///
    /// [`InvalidRepositoryAddress`] for whatever is not the address of a **Repository** on one
    /// of the three hosts, whichever way it is not.
    pub fn new(typed: &str) -> Result<Self, InvalidRepositoryAddress> {
        Self::read(typed.trim()).ok_or(InvalidRepositoryAddress)
    }

    fn read(address: &str) -> Option<Self> {
        if address.contains(char::is_whitespace) {
            return None;
        }
        let address = without_web_scheme(address);
        let address = address.split(['?', '#']).next()?;
        let (host, path) = address.split_once('/')?;
        let host = RepositoryHost::named(host)?;
        let path = repository_path(host, path)?;
        Some(Self { host, path })
    }

    /// The host the **Repository** is on.
    #[must_use]
    pub const fn host(&self) -> RepositoryHost {
        self.host
    }

    /// The path of the **Repository** on its host, as `owner/name`, or with the subgroups
    /// between them on GitLab.com; in the capitals it was typed in.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }
}

/// `address` without its `http://` or `https://`, if it has either.
fn without_web_scheme(address: &str) -> &str {
    match address.split_once("://") {
        Some((scheme, rest))
            if scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http") =>
        {
            rest
        }
        _ => address,
    }
}

/// The part of `path` that names a **Repository** on `host`, if its owner, its subgroups and its
/// name keep their patterns.
fn repository_path(host: RepositoryHost, path: &str) -> Option<String> {
    let segments = path.trim_end_matches('/').split('/');
    let mut segments: Vec<&str> = match host {
        RepositoryHost::GitHub | RepositoryHost::Codeberg => segments.take(2).collect(),
        RepositoryHost::GitLab => segments.take_while(|segment| *segment != "-").collect(),
    };
    let name = segments.pop()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    if segments.is_empty() || !segments.iter().all(|owner| is_owner(owner)) || !is_name(name) {
        return None;
    }
    segments.push(name);
    let path = segments.join("/");
    (path.len() <= MAX_PATH_CHARACTERS).then_some(path)
}

/// Whether `segment` may name an owner or a subgroup: ASCII letters, digits, `-`, `_` and `.`,
/// beginning with a letter, a digit or `_`.
fn is_owner(segment: &str) -> bool {
    has_only_path_characters(segment) && !segment.starts_with(['-', '.'])
}

/// Whether `segment` may name a **Repository**: the characters of an owner in any order, but not
/// the `.` and `..` that walk a path, nor a second `.git`, which no host lets a name end in.
fn is_name(segment: &str) -> bool {
    has_only_path_characters(segment)
        && !matches!(segment, "." | "..")
        && !segment.ends_with(".git")
}

fn has_only_path_characters(segment: &str) -> bool {
    !segment.is_empty()
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFUSED: Result<(RepositoryHost, String), InvalidRepositoryAddress> =
        Err(InvalidRepositoryAddress);

    fn read(typed: &str) -> Result<(RepositoryHost, String), InvalidRepositoryAddress> {
        RepositoryAddress::new(typed).map(|address| (address.host(), address.path().to_owned()))
    }

    #[test]
    fn every_accepted_form_of_an_address_reads_to_the_same_host_and_path() {
        for (host, domain_name, page) in [
            (RepositoryHost::GitHub, "github.com", "/tree/main/docs"),
            (RepositoryHost::GitLab, "gitlab.com", "/-/tree/main/docs"),
            (
                RepositoryHost::Codeberg,
                "codeberg.org",
                "/src/branch/main/docs",
            ),
        ] {
            for before in [
                "",
                "http://",
                "https://",
                "HTTPS://",
                "www.",
                "http://www.",
                "https://www.",
                "  https://",
            ] {
                for after in [
                    "",
                    "/",
                    ".git",
                    ".git/",
                    "?tab=readme",
                    "#readme",
                    "/?tab=readme#top",
                    ".git?a=/b#c",
                    page,
                    &format!("{page}/?a=b#c"),
                    " \n",
                ] {
                    let typed = format!("{before}{domain_name}/minka-ec/farmacias.web{after}");

                    assert_eq!(
                        read(&typed),
                        Ok((host, "minka-ec/farmacias.web".to_owned())),
                        "{typed:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_host_is_read_in_any_capitals_and_a_path_keeps_its_own() {
        assert_eq!(
            read("https://WWW.GitHub.com/Minka-EC/Farmacias"),
            Ok((RepositoryHost::GitHub, "Minka-EC/Farmacias".to_owned()))
        );
    }

    #[test]
    fn a_gitlab_path_is_taken_whole_with_its_subgroups() {
        for typed in [
            "https://gitlab.com/minka/salud/quito/farmacias",
            "gitlab.com/minka/salud/quito/farmacias.git",
            "gitlab.com/minka/salud/quito/farmacias/",
        ] {
            assert_eq!(
                read(typed),
                Ok((
                    RepositoryHost::GitLab,
                    "minka/salud/quito/farmacias".to_owned()
                )),
                "{typed:?}"
            );
        }
    }

    #[test]
    fn a_gitlab_path_is_cut_at_the_dash_that_begins_a_page() {
        for typed in [
            "https://gitlab.com/minka/salud/farmacias/-/blob/main/README.md",
            "https://gitlab.com/minka/salud/farmacias/-/issues/-/4",
            "https://gitlab.com/minka/salud/farmacias/-/",
        ] {
            assert_eq!(
                read(typed),
                Ok((RepositoryHost::GitLab, "minka/salud/farmacias".to_owned())),
                "{typed:?}"
            );
        }
    }

    #[test]
    fn another_host_is_refused_however_much_it_looks_like_one_of_the_three() {
        for typed in [
            "https://github.com.example.org/minka/farmacias",
            "https://gitlab.example.org/minka/farmacias",
            "https://notgithub.com/minka/farmacias",
            "https://gist.github.com/minka/farmacias",
            "https://www.www.github.com/minka/farmacias",
            "https://example.org/github.com/minka/farmacias",
            "https://github.com:8443/minka/farmacias",
            "https://github.com./minka/farmacias",
            "https://github.com\\.example.org/minka/farmacias",
            "https://bitbucket.org/minka/farmacias",
        ] {
            assert_eq!(read(typed), REFUSED, "{typed:?}");
        }
    }

    #[test]
    fn an_address_with_a_user_name_before_the_host_is_refused() {
        for typed in [
            "https://minka@github.com/minka/farmacias",
            "https://minka:secreto@github.com/minka/farmacias",
            "https://github.com@example.org/minka/farmacias",
        ] {
            assert_eq!(read(typed), REFUSED, "{typed:?}");
        }
    }

    #[test]
    fn an_ssh_address_and_any_other_scheme_are_refused() {
        for typed in [
            "git@github.com:minka/farmacias.git",
            "ssh://git@github.com/minka/farmacias.git",
            "ssh://github.com/minka/farmacias",
            "git://github.com/minka/farmacias.git",
            "git+https://github.com/minka/farmacias",
            "https://https://github.com/minka/farmacias",
            "//github.com/minka/farmacias",
        ] {
            assert_eq!(read(typed), REFUSED, "{typed:?}");
        }
    }

    #[test]
    fn text_that_is_no_address_is_refused() {
        for typed in [
            "",
            "   ",
            "farmacias",
            "minka/farmacias",
            "el repositorio de las farmacias",
            "github.com/minka/farmacias/ es este",
            "https://github.com/minka/farmacias https://github.com/minka/agua",
        ] {
            assert_eq!(read(typed), REFUSED, "{typed:?}");
        }
    }

    #[test]
    fn an_address_that_stops_before_the_repositorys_name_is_refused() {
        for host in RepositoryHost::ALL {
            for path in ["", "/", "/minka", "/minka/", "/minka/?a=b", "/minka/.git"] {
                let typed = format!("https://{}{path}", host.domain_name());

                assert_eq!(read(&typed), REFUSED, "{typed:?}");
            }
        }
        assert_eq!(read("https://gitlab.com/minka/-/issues"), REFUSED);
    }

    #[test]
    fn an_owner_or_a_name_outside_the_pattern_is_refused() {
        for host in RepositoryHost::ALL {
            for path in [
                "-minka/farmacias",
                ".minka/farmacias",
                "../farmacias",
                "/minka/farmacias",
                "min%6Ba/farmacias",
                "miñka/farmacias",
                "minka/.",
                "minka/..",
                "minka/farmácias",
                "minka/farma%2Fcias",
                "minka/farma&cias",
                "minka/farma:cias",
                "minka/farmacias.git.git",
                "minka\\farmacias/web",
            ] {
                let typed = format!("https://{}/{path}", host.domain_name());

                assert_eq!(read(&typed), REFUSED, "{typed:?}");
            }
        }
    }

    #[test]
    fn a_gitlab_subgroup_is_held_to_the_pattern_of_an_owner() {
        for typed in [
            "https://gitlab.com/minka/../farmacias",
            "https://gitlab.com/minka//farmacias",
            "https://gitlab.com/minka/sal%75d/farmacias",
        ] {
            assert_eq!(read(typed), REFUSED, "{typed:?}");
        }
    }

    #[test]
    fn a_name_may_begin_with_a_dot_a_dash_or_an_underscore() {
        for name in [".github", "-", "-farmacias", "_farmacias", "v2.0"] {
            assert_eq!(
                read(&format!("https://github.com/minka_ec/{name}")),
                Ok((RepositoryHost::GitHub, format!("minka_ec/{name}"))),
                "{name:?}"
            );
        }
    }

    #[test]
    fn a_path_of_255_characters_is_accepted_and_one_of_256_is_refused() {
        for host in RepositoryHost::ALL {
            let longest = format!("minka/{}", "a".repeat(249));

            assert_eq!(
                read(&format!("{}/{longest}", host.domain_name())),
                Ok((host, longest.clone()))
            );
            assert_eq!(read(&format!("{}/{longest}a", host.domain_name())), REFUSED);
        }
    }
}
