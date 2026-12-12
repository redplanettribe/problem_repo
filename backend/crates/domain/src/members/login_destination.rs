/// Where a login returns the person to once they are logged in, when they logged in on the way
/// to somewhere other than the home page (spec #202).
///
/// A fixed list, so that login cannot be used as an open redirect: a login attempt keeps one
/// of these, never an address, and a code that names none of them is ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoginDestination {
    /// The form a **Member** posts a **Problem** with.
    PostingForm,
}

impl LoginDestination {
    /// Every destination a login can return to.
    pub const ALL: [Self; 1] = [Self::PostingForm];

    /// The destination's code, as the login page passes it on and as it is stored.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::PostingForm => "publicar",
        }
    }

    /// The destination whose code is `code`, or `None` when it is not on the list.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|destination| destination.code() == code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_destination_is_found_by_its_code() {
        for destination in LoginDestination::ALL {
            assert_eq!(
                LoginDestination::from_code(destination.code()),
                Some(destination)
            );
        }
    }

    #[test]
    fn the_posting_form_is_publicar() {
        assert_eq!(
            LoginDestination::from_code("publicar"),
            Some(LoginDestination::PostingForm)
        );
    }

    #[test]
    fn a_code_off_the_list_names_no_destination() {
        for code in [
            "",
            "Publicar",
            "/publicar",
            "https://otro.example/",
            "perfil",
        ] {
            assert_eq!(LoginDestination::from_code(code), None, "{code:?}");
        }
    }
}
