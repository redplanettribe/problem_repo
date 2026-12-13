/// Where a login returns the person to once they are logged in, when they logged in on the way
/// to somewhere other than the home page (specs #202 and #237).
///
/// A fixed list of pages, so that login cannot be used as an open redirect: a login attempt
/// keeps the code of one of them, never an address, and a code that names none of them is
/// ignored. One destination carries a value, a **Problem's** number, read as a number and
/// nothing else, so the page it names is always one of the site's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoginDestination {
    /// The form a **Member** posts a **Problem** with: `publicar`.
    PostingForm,
    /// The list of **Problems** ordered by **Votes**, most first: `mas-votados`.
    MostVoted,
    /// The page of one **Problem**: `problema-<number>`.
    ProblemPage(DestinationNumber),
}

/// The code of the posting form.
const POSTING_FORM: &str = "publicar";

/// The code of the list ordered by **Votes**.
const MOST_VOTED: &str = "mas-votados";

/// What the code of a **Problem's** page starts with, before its number.
const PROBLEM_PAGE: &str = "problema-";

impl LoginDestination {
    /// The page of the **Problem** numbered `number`, or `None` when no **Problem** could have
    /// that number: it is not positive.
    #[must_use]
    pub fn problem_page(number: i64) -> Option<Self> {
        DestinationNumber::new(number).map(Self::ProblemPage)
    }

    /// The destination's code, as the login page passes it on and as it is stored.
    #[must_use]
    pub fn code(self) -> String {
        match self {
            Self::PostingForm => POSTING_FORM.to_owned(),
            Self::MostVoted => MOST_VOTED.to_owned(),
            Self::ProblemPage(number) => format!("{PROBLEM_PAGE}{}", number.get()),
        }
    }

    /// The destination whose code is `code`, or `None` when it is not on the list.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            POSTING_FORM => Some(Self::PostingForm),
            MOST_VOTED => Some(Self::MostVoted),
            _ => code
                .strip_prefix(PROBLEM_PAGE)
                .and_then(DestinationNumber::parse)
                .map(Self::ProblemPage),
        }
    }
}

/// The number of the **Problem** a login returns to: positive and small enough for the column,
/// as every **Problem's** number is (ADR 0018). Whether a visible **Problem** has it is for
/// its page to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DestinationNumber(i64);

impl DestinationNumber {
    /// `number`, when it is positive.
    #[must_use]
    pub const fn new(number: i64) -> Option<Self> {
        if number > 0 { Some(Self(number)) } else { None }
    }

    /// The number written as the site writes it: digits only, no sign, no leading zero, and
    /// small enough for the column. Any other spelling names no number, so one destination
    /// is never stored under two codes.
    fn parse(text: &str) -> Option<Self> {
        let as_the_site_writes_it = !text.is_empty()
            && !text.starts_with('0')
            && text.bytes().all(|byte| byte.is_ascii_digit());
        if !as_the_site_writes_it {
            return None;
        }
        text.parse().ok().and_then(Self::new)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn every_destination_is_found_by_its_code() {
        for destination in [
            LoginDestination::PostingForm,
            LoginDestination::MostVoted,
            LoginDestination::problem_page(12).unwrap(),
            LoginDestination::problem_page(i64::MAX).unwrap(),
        ] {
            assert_eq!(
                LoginDestination::from_code(&destination.code()),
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
        assert_eq!(LoginDestination::PostingForm.code(), "publicar");
    }

    #[test]
    fn the_list_by_votes_is_mas_votados() {
        assert_eq!(
            LoginDestination::from_code("mas-votados"),
            Some(LoginDestination::MostVoted)
        );
        assert_eq!(LoginDestination::MostVoted.code(), "mas-votados");
    }

    #[test]
    fn a_problems_page_is_problema_and_its_number() {
        let destination = LoginDestination::from_code("problema-12");

        assert_eq!(destination, LoginDestination::problem_page(12));
        assert_eq!(destination.unwrap().code(), "problema-12");
    }

    #[test]
    fn no_problem_has_a_number_that_is_not_positive() {
        assert_eq!(LoginDestination::problem_page(0), None);
        assert_eq!(LoginDestination::problem_page(-12), None);
    }

    #[test]
    fn a_code_off_the_list_names_no_destination() {
        for code in [
            "",
            "Publicar",
            "/publicar",
            "https://otro.example/",
            "perfil",
            "mas-votados/",
            "Mas-votados",
            "problema",
            "problema-",
            "problema-0",
            "problema-012",
            "problema--12",
            "problema-+12",
            "problema- 12",
            "problema-12 ",
            "problema-abc",
            "problema-12abc",
            "problema-1.5",
            "problema-12/../x",
            "problema-١٢",
            "problema-9223372036854775808",
            "problema-99999999999999999999999",
            "Problema-12",
            "/problemas/12",
        ] {
            assert_eq!(LoginDestination::from_code(code), None, "{code:?}");
        }
    }
}
