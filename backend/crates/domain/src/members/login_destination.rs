use crate::problems::PostKind;

/// Where a login returns the person to once they are logged in, when they logged in on the way
/// to somewhere other than the home page (specs #202, #237, #333, #402 and #480).
///
/// A fixed list of pages, so that login cannot be used as an open redirect: a login attempt
/// keeps the code of one of them, never an address, and a code that names none of them is
/// ignored. The values some destinations carry, the number of a post or of a **Comment**, are read
/// as numbers and nothing else, so the page each names is always one of the site's.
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
    /// The form at the end of the thread of one post, where a **Member** writes a **Comment**:
    /// `problema-<number>-comentar` or `solucion-<number>-comentar`.
    CommentForm(PostKind, DestinationNumber),
    /// One **Comment**: `problema-<number>-comentario-<number>` or
    /// `solucion-<number>-comentario-<number>`. It carries the number of its post too, so that
    /// its address is built without a read.
    Comment {
        kind: PostKind,
        post: DestinationNumber,
        comment: DestinationNumber,
    },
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

/// What the code of the form for a **Comment** ends with, after that of its post's page.
const COMMENT_FORM: &str = "-comentar";

/// What stands between the code of a post's page and the number of a **Comment** under it.
const COMMENT: &str = "-comentario-";

/// What the code of the page of a post of `kind` starts with, before its number.
const fn post_page_prefix(kind: PostKind) -> &'static str {
    match kind {
        PostKind::Problem => PROBLEM_PAGE,
        PostKind::Solution => SOLUTION_PAGE,
    }
}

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
            Self::CommentForm(kind, post) => {
                format!("{}{}{COMMENT_FORM}", post_page_prefix(kind), post.get())
            }
            Self::Comment {
                kind,
                post,
                comment,
            } => format!(
                "{}{}{COMMENT}{}",
                post_page_prefix(kind),
                post.get(),
                comment.get()
            ),
        }
    }

    /// The destination whose code is `code`, or `None` when it is not on the list.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            POSTING_FORM => Some(Self::PostingForm),
            MOST_VOTED => Some(Self::MostVoted),
            SOLUTION_POSTING_FORM => Some(Self::SolutionPostingForm),
            _ => {
                let numbered =
                    |prefix| code.strip_prefix(prefix).and_then(DestinationNumber::parse);
                numbered(PROBLEM_PAGE)
                    .map(Self::ProblemPage)
                    .or_else(|| numbered(PROPOSING_BLOCK).map(Self::ProposingBlock))
                    .or_else(|| numbered(SOLUTION_PAGE).map(Self::SolutionPage))
                    .or_else(|| numbered(ADDRESSING_BLOCK).map(Self::AddressingBlock))
                    .or_else(|| Self::about_comments(PostKind::Problem, code))
                    .or_else(|| Self::about_comments(PostKind::Solution, code))
            }
        }
    }

    /// The form for a **Comment** or the **Comment** that `code` names under a post of `kind`.
    fn about_comments(kind: PostKind, code: &str) -> Option<Self> {
        let under_post = code.strip_prefix(post_page_prefix(kind))?;
        if let Some(post) = under_post.strip_suffix(COMMENT_FORM) {
            return DestinationNumber::parse(post).map(|post| Self::CommentForm(kind, post));
        }
        let (post, comment) = under_post.split_once(COMMENT)?;
        Some(Self::Comment {
            kind,
            post: DestinationNumber::parse(post)?,
            comment: DestinationNumber::parse(comment)?,
        })
    }
}

/// The number of the **Problem**, the **Solution** or the **Comment** a login returns to: positive
/// and small enough for the column, as every number of each is (ADR 0018, ADR 0029). Whether one
/// anyone can see has it is for its page to answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DestinationNumber(i64);

impl DestinationNumber {
    /// `number`, or `None` when it is not positive, which no post's or **Comment's** is.
    #[must_use]
    pub fn new(number: i64) -> Option<Self> {
        (number > 0).then_some(Self(number))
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
            LoginDestination::CommentForm(PostKind::Problem, DestinationNumber(i64::MAX)),
            LoginDestination::CommentForm(PostKind::Solution, DestinationNumber(i64::MAX)),
            LoginDestination::Comment {
                kind: PostKind::Problem,
                post: DestinationNumber(i64::MAX),
                comment: DestinationNumber(i64::MAX),
            },
            LoginDestination::Comment {
                kind: PostKind::Solution,
                post: DestinationNumber(i64::MAX),
                comment: DestinationNumber(i64::MAX),
            },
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
    fn the_form_for_a_comment_is_its_posts_page_and_comentar() {
        for (code, kind) in [
            ("problema-12-comentar", PostKind::Problem),
            ("solucion-12-comentar", PostKind::Solution),
        ] {
            let destination = LoginDestination::CommentForm(kind, DestinationNumber(12));

            assert_eq!(LoginDestination::from_code(code), Some(destination));
            assert_eq!(destination.code(), code);
        }
    }

    #[test]
    fn a_comment_is_its_posts_page_and_comentario_and_its_number() {
        for (code, kind) in [
            ("problema-12-comentario-57", PostKind::Problem),
            ("solucion-12-comentario-57", PostKind::Solution),
        ] {
            let destination = LoginDestination::Comment {
                kind,
                post: DestinationNumber(12),
                comment: DestinationNumber(57),
            };

            assert_eq!(LoginDestination::from_code(code), Some(destination));
            assert_eq!(destination.code(), code);
        }
    }

    #[test]
    fn a_number_no_post_has_names_no_destination() {
        assert_eq!(DestinationNumber::new(12), Some(DestinationNumber(12)));
        for number in [0, -1, i64::MIN] {
            assert_eq!(DestinationNumber::new(number), None, "{number}");
        }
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
            "comentar",
            "problema-comentar",
            "problema--comentar",
            "problema-0-comentar",
            "problema-012-comentar",
            "problema-abc-comentar",
            "problema-9223372036854775808-comentar",
            "problema-12-comentar-",
            "problema-12-comentar-57",
            "problema-12-Comentar",
            "problema-12-comentario",
            "problema-12-comentario-",
            "problema-12-comentario-0",
            "problema-12-comentario-057",
            "problema-12-comentario-abc",
            "problema-12-comentario-+57",
            "problema-12-comentario-9223372036854775808",
            "problema-12-comentario-57/../x",
            "problema-12-comentario-57-comentar",
            "problema-12-comentarios-57",
            "problema-0-comentario-57",
            "solucion-012-comentario-57",
            "solucion--comentario-57",
            "solucion-para-12-comentar",
            "otro-problema-12-comentario-57",
            "Solucion-12-comentar",
            "/problemas/12#comentar",
            "/problemas/12/comentarios/57",
        ] {
            assert_eq!(LoginDestination::from_code(code), None, "{code:?}");
        }
    }
}
