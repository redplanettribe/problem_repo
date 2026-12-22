/// Where a login returns the person to once they are logged in, when they logged in on the way
/// to somewhere other than the home page (specs #202, #237, #333 and #402).
///
/// A fixed list of pages, so that login cannot be used as an open redirect: a login attempt
/// keeps the code of one of them, never an address, and a code that names none of them is
/// ignored. Four destinations carry a value, a post's number, read as a number and nothing else,
/// so the page each names is always one of the site's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LoginDestination {
    /// The form a **Member** posts a **Problem** with: `publicar`.
    PostingForm,
    /// The list of **Problems** ordered by **Votes**, most first: `mas-votados`.
    MostVoted,
    /// The page of one **Problem**: `problema-<number>`.
    ProblemPage(DestinationNumber),
    /// The block on one **Problem's** page that proposes a **Solution** for it:
    /// `solucion-para-<number>`.
    ProposingBlock(DestinationNumber),
    /// The page of one **Solution**, where a **Vote** on it pressed there or on its card in any list
    /// returns: `solucion-<number>`.
    SolutionPage(DestinationNumber),
    /// The block on one **Solution's** page where a **Member** says that it addresses another
    /// **Problem**: `otro-problema-<number>`, the **Solution's**.
    AddressingBlock(DestinationNumber),
    /// The form a **Member** posts a **Solution** with, started from no **Problem's** page:
    /// `publicar-solucion`.
    SolutionPostingForm,
    /// The list of **Solutions** ordered by **Votes**, most first: `soluciones-mas-votadas`.
    MostVotedSolutions,
}

/// The code of the posting form.
const POSTING_FORM: &str = "publicar";

/// The code of the list ordered by **Votes**.
const MOST_VOTED: &str = "mas-votados";

/// What the code of a **Problem's** page starts with, before its number.
const PROBLEM_PAGE: &str = "problema-";

/// What the code of the block that proposes a **Solution** starts with, before the number of
/// its **Problem**.
const PROPOSING_BLOCK: &str = "solucion-para-";

/// What the code of a **Solution's** page starts with, before its number.
const SOLUTION_PAGE: &str = "solucion-";

/// What the code of the block that says a **Solution** addresses another **Problem** starts
/// with, before the number of the **Solution**.
const ADDRESSING_BLOCK: &str = "otro-problema-";

/// The code of the form that posts a **Solution** from no **Problem's** page.
const SOLUTION_POSTING_FORM: &str = "publicar-solucion";

/// The code of the list of **Solutions** ordered by **Votes**.
const MOST_VOTED_SOLUTIONS: &str = "soluciones-mas-votadas";

impl LoginDestination {
    /// The destination's code, as the login page passes it on and as it is stored.
    #[must_use]
    pub fn code(self) -> String {
        match self {
            Self::PostingForm => POSTING_FORM.to_owned(),
            Self::MostVoted => MOST_VOTED.to_owned(),
            Self::ProblemPage(number) => format!("{PROBLEM_PAGE}{}", number.get()),
            Self::ProposingBlock(number) => format!("{PROPOSING_BLOCK}{}", number.get()),
            Self::SolutionPage(number) => format!("{SOLUTION_PAGE}{}", number.get()),
            Self::AddressingBlock(number) => format!("{ADDRESSING_BLOCK}{}", number.get()),
            Self::SolutionPostingForm => SOLUTION_POSTING_FORM.to_owned(),
            Self::MostVotedSolutions => MOST_VOTED_SOLUTIONS.to_owned(),
        }
    }

    /// The destination whose code is `code`, or `None` when it is not on the list.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            POSTING_FORM => Some(Self::PostingForm),
            MOST_VOTED => Some(Self::MostVoted),
            SOLUTION_POSTING_FORM => Some(Self::SolutionPostingForm),
            MOST_VOTED_SOLUTIONS => Some(Self::MostVotedSolutions),
            _ => {
                let numbered =
                    |prefix| code.strip_prefix(prefix).and_then(DestinationNumber::parse);
                numbered(PROBLEM_PAGE)
                    .map(Self::ProblemPage)
                    .or_else(|| numbered(PROPOSING_BLOCK).map(Self::ProposingBlock))
                    .or_else(|| numbered(SOLUTION_PAGE).map(Self::SolutionPage))
                    .or_else(|| numbered(ADDRESSING_BLOCK).map(Self::AddressingBlock))
            }
        }
    }
}

/// The number of the **Problem** or the **Solution** whose page a login returns to: positive and
/// small enough for the column, as every number of either is (ADR 0018). Whether one anyone can
/// see has it is for its page to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DestinationNumber(i64);

impl DestinationNumber {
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
        text.parse()
            .ok()
            .filter(|&number: &i64| number > 0)
            .map(Self)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_destination_is_found_by_its_code() {
        for destination in [
            LoginDestination::PostingForm,
            LoginDestination::MostVoted,
            LoginDestination::ProblemPage(DestinationNumber(12)),
            LoginDestination::ProblemPage(DestinationNumber(i64::MAX)),
            LoginDestination::ProposingBlock(DestinationNumber(12)),
            LoginDestination::ProposingBlock(DestinationNumber(i64::MAX)),
            LoginDestination::SolutionPage(DestinationNumber(12)),
            LoginDestination::SolutionPage(DestinationNumber(i64::MAX)),
            LoginDestination::AddressingBlock(DestinationNumber(12)),
            LoginDestination::AddressingBlock(DestinationNumber(i64::MAX)),
            LoginDestination::SolutionPostingForm,
            LoginDestination::MostVotedSolutions,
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
        let destination = LoginDestination::ProblemPage(DestinationNumber(12));

        assert_eq!(
            LoginDestination::from_code("problema-12"),
            Some(destination)
        );
        assert_eq!(destination.code(), "problema-12");
    }

    #[test]
    fn the_block_that_proposes_a_solution_is_solucion_para_and_its_problems_number() {
        let destination = LoginDestination::ProposingBlock(DestinationNumber(12));

        assert_eq!(
            LoginDestination::from_code("solucion-para-12"),
            Some(destination)
        );
        assert_eq!(destination.code(), "solucion-para-12");
    }

    #[test]
    fn a_solutions_page_is_solucion_and_its_number() {
        let destination = LoginDestination::SolutionPage(DestinationNumber(12));

        assert_eq!(
            LoginDestination::from_code("solucion-12"),
            Some(destination)
        );
        assert_eq!(destination.code(), "solucion-12");
    }

    #[test]
    fn the_block_that_says_it_addresses_another_problem_is_otro_problema_and_the_solutions_number()
    {
        let destination = LoginDestination::AddressingBlock(DestinationNumber(12));

        assert_eq!(
            LoginDestination::from_code("otro-problema-12"),
            Some(destination)
        );
        assert_eq!(destination.code(), "otro-problema-12");
    }

    #[test]
    fn the_form_that_posts_a_solution_is_publicar_solucion() {
        assert_eq!(
            LoginDestination::from_code("publicar-solucion"),
            Some(LoginDestination::SolutionPostingForm)
        );
        assert_eq!(
            LoginDestination::SolutionPostingForm.code(),
            "publicar-solucion"
        );
    }

    #[test]
    fn the_list_of_solutions_by_votes_is_soluciones_mas_votadas() {
        assert_eq!(
            LoginDestination::from_code("soluciones-mas-votadas"),
            Some(LoginDestination::MostVotedSolutions)
        );
        assert_eq!(
            LoginDestination::MostVotedSolutions.code(),
            "soluciones-mas-votadas"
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
            "solucion-para",
            "solucion-para-",
            "solucion-para-0",
            "solucion-para-012",
            "solucion-para-12/../x",
            "solucion-para-9223372036854775808",
            "Solucion-para-12",
            "solucion",
            "solucion-",
            "solucion-0",
            "solucion-012",
            "solucion-12/../x",
            "solucion-9223372036854775808",
            "Solucion-12",
            "/soluciones/12",
            "otro-problema",
            "otro-problema-",
            "otro-problema-0",
            "otro-problema-012",
            "otro-problema-12/../x",
            "Otro-problema-12",
            "publicar-",
            "publicar-solucion-12",
            "Publicar-solucion",
            "/publicar/solucion",
            "soluciones",
            "soluciones-mas-votadas/",
            "Soluciones-mas-votadas",
        ] {
            assert_eq!(LoginDestination::from_code(code), None, "{code:?}");
        }
    }
}
