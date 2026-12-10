/// What a person typed is not an email address a **Login code** can be sent to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not an email address")]
pub struct InvalidEmailAddress;

/// The longest address a mail server accepts (RFC 5321).
const MAX_LENGTH: usize = 254;

/// An email address as a **Login** keeps it: trimmed and lowercased, with no provider-specific
/// alias folding (ADR 0012).
///
/// Two spellings that differ only in capitals or surrounding spaces are one address, so they
/// are one **Login** and are counted together by the caps on sending (ADR 0015).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EmailAddress(String);

impl EmailAddress {
    /// The address a person `typed`, trimmed and lowercased.
    ///
    /// The check is deliberately loose: whether a mailbox exists is proven by the **Login
    /// code** reaching it, not by its spelling. It only refuses what could never be delivered.
    ///
    /// # Errors
    ///
    /// [`InvalidEmailAddress`] unless `typed` is one name, one `@` and a domain with a dot, in
    /// ASCII without spaces. Amazon SES delivers to no address written outside ASCII.
    pub fn new(typed: &str) -> Result<Self, InvalidEmailAddress> {
        let address = typed.trim().to_ascii_lowercase();
        if is_deliverable(&address) {
            Ok(Self(address))
        } else {
            Err(InvalidEmailAddress)
        }
    }

    /// Rebuilds an address an adapter read from storage; nothing is validated.
    #[must_use]
    pub const fn from_storage(address: String) -> Self {
        Self(address)
    }

    /// The address as it is stored and as mail is sent to it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_deliverable(address: &str) -> bool {
    let Some((name, domain)) = address.split_once('@') else {
        return false;
    };
    address.len() <= MAX_LENGTH
        && address.bytes().all(|byte| byte.is_ascii_graphic())
        && !name.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && domain.split('.').all(|label| !label.is_empty())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn an_address_is_kept_trimmed_and_lowercased() {
        let address = EmailAddress::new("  Ana.Perez@Correo.COM \n").unwrap();

        assert_eq!(address.as_str(), "ana.perez@correo.com");
    }

    #[test]
    fn two_spellings_that_differ_in_capitals_and_spaces_are_one_address() {
        assert_eq!(
            EmailAddress::new("ANA@correo.com ").unwrap(),
            EmailAddress::new("ana@correo.com").unwrap()
        );
    }

    #[test]
    fn an_alias_is_not_folded_into_the_address_it_delivers_to() {
        let address = EmailAddress::new("ana+sitio@correo.com").unwrap();

        assert_eq!(address.as_str(), "ana+sitio@correo.com");
    }

    #[test]
    fn what_could_never_be_delivered_is_not_an_address() {
        for typed in [
            "",
            "   ",
            "ana",
            "ana@",
            "@correo.com",
            "ana@correo",
            "ana@correo.",
            "ana@.com",
            "ana@correo..com",
            "ana@@correo.com",
            "ana@correo@otro.com",
            "ana perez@correo.com",
            "ana@cor reo.com",
            "ana@correo.com\nbcc: otra@correo.com",
            "añá@correo.com",
            "ana@correó.com",
        ] {
            assert_eq!(
                EmailAddress::new(typed),
                Err(InvalidEmailAddress),
                "{typed:?}"
            );
        }
    }

    #[test]
    fn an_address_longer_than_a_mail_server_accepts_is_not_an_address() {
        let longest = format!("{}@correo.com", "a".repeat(243));
        let too_long = format!("{}@correo.com", "a".repeat(244));

        assert_eq!(EmailAddress::new(&longest).unwrap().as_str().len(), 254);
        assert_eq!(EmailAddress::new(&too_long), Err(InvalidEmailAddress));
    }

    #[test]
    fn an_address_rebuilt_from_storage_is_kept_as_stored() {
        let address = EmailAddress::from_storage("ana@correo.com".to_owned());

        assert_eq!(address.as_str(), "ana@correo.com");
    }
}
