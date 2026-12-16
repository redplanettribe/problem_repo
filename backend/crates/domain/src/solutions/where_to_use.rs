/// The most characters **Where to use it** may have, counted as it is stored, scheme included.
const MAX_CHARACTERS: usize = 200;

/// The most characters DNS allows between two dots of a domain name.
const MAX_LABEL_CHARACTERS: usize = 63;

/// The only scheme accepted, and the one an address without any is read with.
const SCHEME: &str = "https";

/// A rule of **Where to use it** that was broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WhereToUseError {
    /// The address holds a space or a control character.
    #[error("Where to use it must not hold spaces or control characters")]
    SpaceOrControlCharacter,
    /// The address has a scheme other than `https`, `http` included.
    #[error("Where to use it must be an https address")]
    NotHttps,
    /// The address has a user name, with or without a password, before its host.
    #[error("Where to use it must not hold a user name or a password")]
    Credentials,
    /// The host is an IP address.
    #[error("Where to use it must name its host, not give an IP address")]
    IpAddress,
    /// The host is not a domain name with a dot, in ASCII, or what follows it is not a port.
    #[error("Where to use it must be on a domain name")]
    NotADomainName,
    /// The address has more than 200 characters.
    #[error("Where to use it must not be longer than 200 characters")]
    TooLong,
}

/// **Where to use it**: the address where a person can use a **Solution** without reading its
/// code. Its shape is checked and it is never fetched, so nothing here says it answers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WhereToUse(String);

impl WhereToUse {
    /// The address a **Member** `typed`, trimmed, with its scheme written out and its host in
    /// lowercase; what follows the host is kept as typed. `None` when `typed` is blank, since a
    /// **Solution** may have nowhere to be used.
    ///
    /// # Errors
    ///
    /// [`WhereToUseError`] naming the first rule broken.
    pub fn new(typed: &str) -> Result<Option<Self>, WhereToUseError> {
        let typed = typed.trim();
        if typed.is_empty() {
            return Ok(None);
        }
        if typed.contains(|character: char| character.is_whitespace() || character.is_control()) {
            return Err(WhereToUseError::SpaceOrControlCharacter);
        }
        let address = without_https(typed)?;
        let host_ends = address.find(['/', '?', '#']).unwrap_or(address.len());
        let (host, rest) = address.split_at(host_ends);
        let host = host.to_ascii_lowercase();
        judge_host_and_port(&host)?;
        let address = format!("{SCHEME}://{host}{rest}");
        if address.chars().count() > MAX_CHARACTERS {
            return Err(WhereToUseError::TooLong);
        }
        Ok(Some(Self(address)))
    }

    /// The address as it is stored and linked to, always beginning with `https://`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What follows `https://` in `address`, or all of it when it has no scheme.
fn without_https(address: &str) -> Result<&str, WhereToUseError> {
    match address.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case(SCHEME) => Ok(rest),
        // A `://` after the host belongs to a path or a query, as in `example.org/?to=http://…`.
        Some((before, _)) if !before.contains(['/', '?', '#']) => Err(WhereToUseError::NotHttps),
        _ => Ok(address),
    }
}

fn judge_host_and_port(typed: &str) -> Result<(), WhereToUseError> {
    if typed.contains('@') {
        return Err(WhereToUseError::Credentials);
    }
    if typed.starts_with('[') {
        return Err(WhereToUseError::IpAddress);
    }
    let (host, port) = match typed.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (typed, None),
    };
    if is_ipv4_address(host) {
        return Err(WhereToUseError::IpAddress);
    }
    if is_domain_name(host) && port.is_none_or(is_port) {
        Ok(())
    } else {
        Err(WhereToUseError::NotADomainName)
    }
}

/// Whether a browser would read `host` as an IPv4 address: it does whenever the last part is a
/// number, decimal or hexadecimal, so `127.1` and `0x7f.1` are addresses too. No top-level
/// domain begins with a digit.
fn is_ipv4_address(host: &str) -> bool {
    host.rsplit('.')
        .next()
        .is_some_and(|last| last.starts_with(|first: char| first.is_ascii_digit()))
}

fn is_domain_name(host: &str) -> bool {
    host.contains('.') && host.split('.').all(is_label)
}

fn is_label(label: &str) -> bool {
    (1..=MAX_LABEL_CHARACTERS).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn is_port(port: &str) -> bool {
    port.bytes().all(|byte| byte.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|number| number > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(typed: &str) -> Result<Option<String>, WhereToUseError> {
        WhereToUse::new(typed).map(|address| address.map(|address| address.as_str().to_owned()))
    }

    fn assert_reads(typed: &str, stored: &str) {
        assert_eq!(read(typed), Ok(Some(stored.to_owned())), "typed {typed:?}");
    }

    fn assert_refused(typed: &str, error: WhereToUseError) {
        assert_eq!(read(typed), Err(error), "typed {typed:?}");
    }

    #[test]
    fn an_https_address_is_kept_as_typed() {
        for address in [
            "https://example.org",
            "https://mapa.example.org/Quito/?capa=Buses#Sur",
            "https://example.org:8443/mapa",
            "https://xn--and-6ma2c.example.org/ñandú",
        ] {
            assert_reads(address, address);
        }
    }

    #[test]
    fn a_blank_address_is_none() {
        for blank in ["", " ", "\t\n", "\u{a0}"] {
            assert_eq!(read(blank), Ok(None), "typed {blank:?}");
        }
    }

    #[test]
    fn an_address_with_no_scheme_is_read_as_https() {
        assert_reads("example.org/mapa", "https://example.org/mapa");
        assert_reads("example.org:8443", "https://example.org:8443");
        assert_reads(
            "example.org/?to=http://example.com",
            "https://example.org/?to=http://example.com",
        );
    }

    #[test]
    fn http_and_any_other_scheme_are_refused() {
        for typed in [
            "http://example.org",
            "HTTP://example.org",
            "ftp://example.org",
            "javascript://example.org/%0Aalert(1)",
            "://example.org",
        ] {
            assert_refused(typed, WhereToUseError::NotHttps);
        }
    }

    #[test]
    fn a_scheme_without_slashes_is_refused_too() {
        for typed in [
            "javascript:alert(1)",
            "data:text/html,hola",
            "mailto:ana@example.org",
            "https:example.org",
        ] {
            assert!(read(typed).is_err(), "typed {typed:?}");
        }
    }

    #[test]
    fn the_scheme_and_the_host_are_lowercased_and_the_rest_is_not() {
        assert_reads(
            "HTTPS://Mapa.Example.ORG/Quito?Capa=Sur",
            "https://mapa.example.org/Quito?Capa=Sur",
        );
    }

    #[test]
    fn a_host_that_is_no_domain_name_with_a_dot_is_refused() {
        for typed in [
            "https://localhost",
            "https://localhost:3000/mapa",
            "mapa",
            "https://",
            "https:///example.org",
            "https://.org",
            "https://example..org",
            "https://example.org.",
            "https://-example.org",
            "https://example-.org",
            "https://exam_ple.org",
            "https://example.org\\mapa",
        ] {
            assert_refused(typed, WhereToUseError::NotADomainName);
        }
    }

    #[test]
    fn a_host_outside_ascii_is_refused() {
        assert_refused("https://ñandú.example.org", WhereToUseError::NotADomainName);
        assert_refused("https://exаmple.org", WhereToUseError::NotADomainName);
    }

    #[test]
    fn a_part_of_the_host_of_63_characters_is_accepted_and_one_of_64_is_refused() {
        let longest = format!("https://{}.org", "a".repeat(63));

        assert_reads(&longest, &longest);
        assert_refused(
            &format!("https://{}.org", "a".repeat(64)),
            WhereToUseError::NotADomainName,
        );
    }

    #[test]
    fn what_follows_the_host_must_be_a_port() {
        for port in ["", "0", "65536", "+80", "80a", "80:80"] {
            assert_refused(
                &format!("https://example.org:{port}/mapa"),
                WhereToUseError::NotADomainName,
            );
        }
    }

    #[test]
    fn an_ip_address_is_refused_however_it_is_written() {
        for typed in [
            "https://127.0.0.1",
            "192.168.0.10:8080/mapa",
            "https://127.1",
            "https://0x7f.0x1",
            "https://2130706433",
            "https://[::1]/mapa",
            "https://[2001:db8::1]:8443",
        ] {
            assert_refused(typed, WhereToUseError::IpAddress);
        }
    }

    #[test]
    fn a_user_name_is_refused_with_a_password_or_without() {
        for typed in [
            "https://ana@example.org",
            "ana@example.org",
            "https://ana:secret@example.org/mapa",
            "https://example.com:443@example.org",
        ] {
            assert_refused(typed, WhereToUseError::Credentials);
        }
    }

    #[test]
    fn an_at_sign_after_the_host_is_no_user_name() {
        assert_reads("https://example.org/@ana", "https://example.org/@ana");
    }

    #[test]
    fn a_space_or_a_control_character_inside_is_refused() {
        for typed in [
            "https://example.org/el mapa",
            "https://exam ple.org",
            "https://example.org/el\u{a0}mapa",
            "https://example.org/el\nmapa",
            "https://example.org/el\0mapa",
        ] {
            assert_refused(typed, WhereToUseError::SpaceOrControlCharacter);
        }
    }

    #[test]
    fn the_whitespace_around_an_address_is_dropped() {
        assert_reads("  https://example.org \n", "https://example.org");
    }

    #[test]
    fn an_address_of_200_characters_is_accepted_and_one_of_201_is_refused() {
        // "https://example.org/" is 20 characters.
        let longest = format!("https://example.org/{}", "ñ".repeat(180));

        assert_reads(&longest, &longest);
        assert_refused(&format!("{longest}a"), WhereToUseError::TooLong);
    }

    #[test]
    fn the_scheme_counts_even_when_it_was_not_typed() {
        let path = "a".repeat(180);

        assert!(read(&format!("example.org/{path}")).is_ok());
        assert_refused(&format!("example.org/{path}a"), WhereToUseError::TooLong);
    }
}
