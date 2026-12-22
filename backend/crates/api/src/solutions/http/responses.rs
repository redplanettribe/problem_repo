use domain::members::{AvatarKey, Username};
use domain::problems::CapReached;
use domain::problems::application::PostingState;
use domain::solutions::application::{ProposingCap, ProposingState, SolutionPostingState};
use domain::text;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::http::pagination::{Page, PageRequest};
use crate::http::posted_by::PostedByResponse;
use crate::http::wait::WaitResponse;
use crate::images::{ImageAddingResponse, ImageReadModel, ImageResponse};
use crate::problems::{
    AddressedProblemReadModel, CategoryReadModel, CategoryResponse, PostingStateResponse,
};
use crate::solutions::infrastructure::{
    CheckedRepositoryReadModel, ProposedSolutionReadModel, SIMILAR_SOLUTIONS_MAX,
    SolutionCardsReadModel, SolutionFilingReadModel, SolutionReadModel, SolutionSearchReadModel,
    SolutionSitemapEntryReadModel, SolutionVotesReadModel,
};

/// What the second step of proposing a **Solution** shows: the **Repository** the **Member**
/// checked, with the **Solution** it already is, if it is one; or why they must go back to the
/// first step. Exactly one of `refusal` and `repository` is null.
// Named `Proposal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Proposal)]
pub struct ProposalResponse {
    /// Why there is nothing to confirm or fill in here, or null when there is.
    // Sent as null rather than left out, so the contract marks both required.
    #[schema(required = true)]
    pub refusal: Option<ProposalRefusalResponse>,
    /// The Repository, as its host described it to this Member; null on a refusal.
    #[schema(required = true)]
    pub repository: Option<RepositoryResponse>,
    /// The Solution the Repository already is; null when it is none yet, and on the refusals
    /// `repositorio-vencido` and `solucion-no-disponible`. In a proposal for a Problem, the Member
    /// is asked to confirm that this Solution addresses that Problem, instead of filling in the
    /// form; on the refusal `ya-atiende`, it already does. In a proposal with no Problem, there is
    /// nothing to fill in either: the Member goes on at this Solution's page.
    #[schema(required = true)]
    pub solution: Option<ProposedSolutionResponse>,
}

impl ProposalResponse {
    /// The Member has no usable check of the Repository.
    pub const fn lapsed() -> Self {
        Self {
            refusal: Some(ProposalRefusalResponse::NoUsableCheck),
            repository: None,
            solution: None,
        }
    }

    /// The Repository the Member's `check` found, which is already `solution`, if it is one.
    pub fn new(
        check: CheckedRepositoryReadModel,
        solution: Option<ProposedSolutionReadModel>,
    ) -> Self {
        let refusal = match &solution {
            Some(solution) if solution.hidden => Some(ProposalRefusalResponse::Hidden),
            Some(solution) if solution.addresses_it => {
                Some(ProposalRefusalResponse::AlreadyAddresses)
            }
            _ => None,
        };
        Self {
            repository: refusal.is_none().then(|| RepositoryResponse::from(check)),
            refusal,
            solution: solution
                .filter(|solution| !solution.hidden)
                .map(ProposedSolutionResponse::from),
        }
    }
}

/// Whether the **Member** asking may post a **Solution** that starts from its **Repository**, and
/// what its form needs before it has a **Problem**.
// Named `SolutionPostingState` in the API contract, as the use case's answer is named in the
// domain.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = SolutionPostingState)]
pub struct SolutionPostingStateResponse {
    /// Whether one more Solution fits, which closes both steps when it does not.
    pub posting: PostingStateResponse,
    /// How long until one more check of a Repository fits, once the Member made 20 in the last
    /// day; null otherwise, and to a Blocked Member. It closes the first step alone: a check
    /// already made still serves the second.
    #[schema(required = true)]
    pub checks_wait: Option<WaitResponse>,
    /// Every Category, in the list's order.
    pub categories: Vec<CategoryResponse>,
}

impl SolutionPostingStateResponse {
    /// The state `state`, beside the list of `categories`.
    pub fn new(state: SolutionPostingState, categories: Vec<CategoryReadModel>) -> Self {
        Self {
            posting: PostingStateResponse::from(state.posting),
            checks_wait: state.checks_used_up.map(WaitResponse::from),
            categories: categories.into_iter().map(CategoryResponse::from).collect(),
        }
    }
}

/// The **Solution** a **Repository** already is, as the second step shows it before the
/// **Member** confirms that it addresses the **Problem** too.
// Named `ProposedSolution` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProposedSolution)]
pub struct ProposedSolutionResponse {
    /// The public number its address carries, which the confirmation names it by.
    pub number: i64,
    pub name: String,
    /// The decorative part of its address, as `SolutionSummary` carries it.
    pub slug: String,
    /// The start of its description, as `SolutionSummary` carries it.
    pub excerpt: String,
}

impl From<ProposedSolutionReadModel> for ProposedSolutionResponse {
    fn from(solution: ProposedSolutionReadModel) -> Self {
        Self {
            number: solution.number,
            slug: text::slug(&solution.name),
            name: solution.name,
            excerpt: text::excerpt(&solution.description),
        }
    }
}

/// Why the second step of proposing cannot go on: the code the **Problem's** page takes as its
/// `error`.
// Named `ProposalRefusal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ProposalRefusal)]
pub enum ProposalRefusalResponse {
    /// No check this Member made of the Repository in the last hour found it public.
    #[serde(rename = "repositorio-vencido")]
    NoUsableCheck,
    /// The Repository is the Solution `solution`, which already addresses this Problem. The
    /// page's address also takes its number, as `solucion`.
    #[serde(rename = "ya-atiende")]
    AlreadyAddresses,
    /// The Repository is a Hidden Solution, its poster told the same.
    #[serde(rename = "solucion-no-disponible")]
    Hidden,
}

/// A public **Repository**, as its host described it when a **Member** checked it. Nothing is
/// asked again later, so it may have been renamed or deleted since (ADR 0025).
// Named `Repository` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Repository)]
pub struct RepositoryResponse {
    /// The domain name of its host: `github.com`, `gitlab.com` or `codeberg.org`. With `path`
    /// after a slash, it is the Repository's address.
    pub host: String,
    /// The path the host gives it, whatever path it was asked for by.
    pub path: String,
    /// The SPDX id of the licence the host detects; null when it detects none.
    #[schema(required = true)]
    pub licence: Option<String>,
}

impl From<CheckedRepositoryReadModel> for RepositoryResponse {
    fn from(check: CheckedRepositoryReadModel) -> Self {
        Self {
            host: check.host,
            path: check.path,
            licence: check.licence,
        }
    }
}

/// An open-source project that addresses one or more **Problems**, in full, as its own page
/// shows it.
// Named `Solution` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Solution)]
pub struct SolutionResponse {
    #[serde(flatten)]
    pub summary: SolutionSummaryResponse,
    /// The whole text, line breaks included.
    pub description: String,
    /// Whether the logged-in **Member** asking posted it; false when nobody is logged in.
    pub posted_by_me: bool,
    /// Whether a maintainer hid it. Only the Member it was posted by reads a **Hidden**
    /// Solution, so only they are ever sent `true`; why it was hidden is never sent.
    pub hidden: bool,
    /// When its poster last edited it, RFC 3339; null when they never did.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub edited_at: Option<OffsetDateTime>,
    /// The **Problems** it addresses that anyone can see, in the order it was said of each;
    /// none once they are all gone. Who said it is never sent.
    pub problems: Vec<AddressedProblemResponse>,
    /// Its **Images**, at most 3, in upload order: the time each was added, then its key.
    pub images: Vec<ImageResponse>,
    /// Whether the logged-in **Member** asking may add one more **Image**, and if not why; null
    /// for anyone but the Member it was posted by.
    #[schema(required = true)]
    pub image_adding: Option<ImageAddingResponse>,
    /// Whether the logged-in **Member** asking may say that it addresses one more **Problem**,
    /// whoever posted it: `blocked`, or the cap on such statements, `perMinute`, `firstDay` or
    /// `perDay`, with its wait. Null when nobody is logged in, and on a **Hidden** Solution, which
    /// nobody may say it of.
    #[schema(required = true)]
    pub addressing: Option<PostingStateResponse>,
}

impl SolutionResponse {
    /// The Solution `solution`, filed as `filing` and holding `votes`, which addresses `problems`,
    /// in their order, and holds `images` in upload order, as read by a Member the upload `cap` refuses one more **Image** from, if
    /// one does, and who may say that it addresses another as `addressing` tells.
    pub fn new(
        solution: SolutionReadModel,
        filing: SolutionFilingReadModel,
        votes: SolutionVotesReadModel,
        problems: Vec<AddressedProblemReadModel>,
        images: Vec<ImageReadModel>,
        cap: Option<CapReached>,
        addressing: Option<PostingState>,
    ) -> Self {
        let image_adding = solution
            .posted_by_me
            .then(|| ImageAddingResponse::new(solution.hidden, images.len(), cap));
        let problem_count = i64::try_from(problems.len()).unwrap_or(i64::MAX);
        let first_problem = problems
            .first()
            .map(|first| FirstProblemResponse::new(first.number, first.title.clone()));
        Self {
            images: images.into_iter().map(ImageResponse::from).collect(),
            image_adding,
            addressing: addressing.map(PostingStateResponse::from),
            description: solution.description.clone(),
            posted_by_me: solution.posted_by_me,
            hidden: solution.hidden,
            edited_at: solution.edited_at,
            problems: problems
                .into_iter()
                .map(AddressedProblemResponse::from)
                .collect(),
            summary: SolutionSummaryResponse::new(
                solution,
                filing,
                votes,
                problem_count,
                first_problem,
            ),
        }
    }
}

/// What the sitemap lists for a **Solution**: what its address is built from, and when it last
/// changed.
// Named `SolutionSitemapEntry` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = SolutionSitemapEntry)]
pub struct SolutionSitemapEntryResponse {
    /// The public number its address carries, from 1 (ADR 0018).
    pub number: i64,
    /// The decorative part of its address, as `Solution` carries it.
    pub slug: String,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<SolutionSitemapEntryReadModel> for SolutionSitemapEntryResponse {
    fn from(solution: SolutionSitemapEntryReadModel) -> Self {
        Self {
            number: solution.number,
            slug: text::slug(&solution.name),
            updated_at: solution.updated_at,
        }
    }
}

/// What the site's sitemap lists from the **Solutions**.
// Named `SolutionSitemap` in the API contract. An object and not a bare list, as the Problems'
// is, so that it can gain the lists of Solutions to index.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = SolutionSitemap)]
pub struct SolutionSitemapResponse {
    /// Every Solution anyone can see, in order of number.
    pub solutions: Vec<SolutionSitemapEntryResponse>,
    /// The slug of each **Category** whose list of Solutions holds at least one: a Solution
    /// anyone can see is filed under it. In the order of the list of Categories. A Category not
    /// among them has an empty list.
    pub categories: Vec<String>,
}

/// A **Problem** a **Solution** addresses.
// Named `AddressedProblem` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = AddressedProblem)]
pub struct AddressedProblemResponse {
    /// The public number its address carries, from 1 (ADR 0018).
    pub number: i64,
    pub title: String,
    /// The decorative part of its address, as `Problem` carries it.
    pub slug: String,
    /// How many **Votes** it holds, from 0.
    #[schema(minimum = 0)]
    pub votes: i64,
}

impl From<AddressedProblemReadModel> for AddressedProblemResponse {
    fn from(problem: AddressedProblemReadModel) -> Self {
        Self {
            number: problem.number,
            slug: text::slug(&problem.title),
            title: problem.title,
            votes: problem.votes,
        }
    }
}

/// The **Solutions** of a **Problem**, as its page lists them.
// Named `ProblemSolutions` in the API contract. An object and not a bare list, since the page
// also needs to know whether the Member may propose one.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemSolutions)]
pub struct ProblemSolutionsResponse {
    /// Every Solution anyone can see that addresses the Problem, most **Votes** first and,
    /// among equal counts, the one it was said of first leading.
    pub solutions: Vec<ProblemSolutionResponse>,
    /// Whether the **Member** asking may propose another; null when nobody is logged in, and on a
    /// **Hidden** Problem, which nobody may propose one for.
    #[schema(required = true)]
    pub proposing: Option<ProposingStateResponse>,
}

impl ProblemSolutionsResponse {
    /// The Solutions `solutions`, in their order, each with what `cards` holds for it by its id,
    /// read by a Member in the state `proposing`.
    pub fn new(
        solutions: Vec<SolutionReadModel>,
        mut cards: SolutionCardsReadModel,
        proposing: Option<ProposingState>,
    ) -> Self {
        Self {
            proposing: proposing.map(ProposingStateResponse::from),
            solutions: solutions
                .into_iter()
                .map(|solution| ProblemSolutionResponse {
                    may_withdraw: solution.may_withdraw,
                    summary: SolutionSummaryResponse::from_cards(solution, &mut cards),
                })
                .collect(),
        }
    }
}

/// A **Solution** as the page of a **Problem** it addresses lists it.
// Named `ProblemSolution` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProblemSolution)]
pub struct ProblemSolutionResponse {
    #[serde(flatten)]
    pub summary: SolutionSummaryResponse,
    /// Whether the logged-in **Member** asking may undo that it addresses this Problem: they
    /// said it, and it addresses another too, a **Hidden** one counted. Who said it is never
    /// sent.
    pub may_withdraw: bool,
}

/// The second list of a **Member's** **Public page**: their **Username**, their **Avatar**, one
/// page of the **Solutions** they posted and the count of their **Problems**, and nothing else
/// about them, as `PublicPage` says nothing else (ADR 0021).
// Named `PublicPageSolutions` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PublicPageSolutions)]
pub struct PublicPageSolutionsResponse {
    /// The **Username**, exactly as the Member typed it.
    pub username: String,
    /// The **Username's** folded form, which the page's address spells.
    pub username_folded: String,
    /// The key of the Member's **Avatar**, as `PublicPage` carries it; null when they have none.
    #[schema(required = true)]
    pub avatar_key: Option<String>,
    /// Whether the logged-in **Member** asking is the one the page is of, who alone is sent
    /// their **Hidden** Solutions; false when nobody is logged in.
    pub is_me: bool,
    /// Whether any of the Solutions they posted is **Hidden**, on whatever page is asked: always
    /// false unless `isMe`, as only they are told of their **Hidden** Solutions.
    pub any_hidden: bool,
    /// How many **Problems** they posted, from 0, as the `total` of
    /// `/api/v1/members/{username}/problems` counts them to the asker.
    #[schema(minimum = 0)]
    pub problem_count: i64,
    /// One page of the Solutions they posted, newest first. `total` counts what the asker sees,
    /// so the Member's own **Hidden** ones only to them.
    pub solutions: Page<PublicPageSolutionResponse>,
}

impl PublicPageSolutionsResponse {
    /// The list of the Member called `username`, with what the asker sees of their posts.
    pub fn new(
        username: &Username,
        avatar: Option<&AvatarKey>,
        is_me: bool,
        any_hidden: bool,
        problem_count: i64,
        solutions: Page<PublicPageSolutionResponse>,
    ) -> Self {
        Self {
            username: username.as_typed().to_owned(),
            username_folded: username.folded().to_owned(),
            avatar_key: avatar.map(|key| key.as_str().to_owned()),
            is_me,
            any_hidden,
            problem_count,
            solutions,
        }
    }
}

/// A **Solution** as a **Public page** lists it: as every list shows it, and whether a maintainer
/// hid it.
// Named `PublicPageSolution` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = PublicPageSolution)]
pub struct PublicPageSolutionResponse {
    #[serde(flatten)]
    pub summary: SolutionSummaryResponse,
    /// Whether a maintainer hid it. Only the Member it was posted by is sent a **Hidden**
    /// Solution, so only they are ever sent `true`; why it was hidden is never sent.
    pub hidden: bool,
}

impl PublicPageSolutionResponse {
    /// Each of `solutions`, in its order, with what `cards` holds for it by its id.
    pub fn each(solutions: Vec<SolutionReadModel>, mut cards: SolutionCardsReadModel) -> Vec<Self> {
        solutions
            .into_iter()
            .map(|solution| Self {
                hidden: solution.hidden,
                summary: SolutionSummaryResponse::from_cards(solution, &mut cards),
            })
            .collect()
    }
}

/// Whether the **Member** asking may propose a **Solution** now, so the block on the **Problem's**
/// page tells them before they give an address. Both fields are null when they may.
// Named `ProposingState` in the API contract, as the use case's answer is named in the domain.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProposingState)]
pub struct ProposingStateResponse {
    /// Why an address would be refused now, whatever it is, or null when it might not be.
    // Sent as null rather than left out, so the contract marks both required.
    #[schema(required = true)]
    pub refusal: Option<ProposingRefusalResponse>,
    /// How long until one more fits, for a limit; null otherwise.
    #[schema(required = true)]
    pub wait: Option<WaitResponse>,
}

impl From<ProposingState> for ProposingStateResponse {
    fn from(state: ProposingState) -> Self {
        let (refusal, wait) = match state {
            ProposingState::Open => (None, None),
            ProposingState::Blocked => (Some(ProposingRefusalResponse::Blocked), None),
            ProposingState::ChecksUsedUp(wait) => (
                Some(ProposingRefusalResponse::ChecksUsedUp),
                Some(WaitResponse::from(wait)),
            ),
            ProposingState::NothingFits(cap) => {
                let (ProposingCap::OnPosts(reached) | ProposingCap::OnStatements(reached)) = cap;
                (
                    Some(ProposingRefusalResponse::from(cap)),
                    Some(WaitResponse::from(reached.wait())),
                )
            }
        };
        Self { refusal, wait }
    }
}

/// Why the **Member** asking may propose no **Solution** now. A block is answered first, then the
/// checks, as the first step checks them. The rest are for a Member who can neither post a
/// Solution nor say that one addresses a Problem: the limit of the two that opens first.
// Named `ProposingRefusal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProposingRefusal)]
pub enum ProposingRefusalResponse {
    /// The Member is Blocked, and may write to the Operator if they think it a mistake.
    Blocked,
    /// The Member checked 20 Repositories in the last day.
    ChecksUsedUp,
    /// The whole site took 60 Solutions in the last hour or 200 in the last day.
    SiteWide,
    /// The Member posted a Solution in the last minute.
    PerMinute,
    /// The Member, within 24 hours of consenting, posted 2 Solutions in the last day.
    FirstDay,
    /// The Member posted 5 Solutions in the last day.
    PerDay,
    /// The Member said in the last minute that a Solution addresses a Problem.
    StatementsPerMinute,
    /// The Member, within 24 hours of consenting, said it of 5 in the last day.
    StatementsFirstDay,
    /// The Member said it of 10 in the last day.
    StatementsPerDay,
}

impl From<ProposingCap> for ProposingRefusalResponse {
    fn from(cap: ProposingCap) -> Self {
        match cap {
            // No cap on statements is the whole site's, so that is always the one on posts.
            ProposingCap::OnPosts(CapReached::SiteWide(_))
            | ProposingCap::OnStatements(CapReached::SiteWide(_)) => Self::SiteWide,
            ProposingCap::OnPosts(CapReached::PerMinute(_)) => Self::PerMinute,
            ProposingCap::OnPosts(CapReached::FirstDay(_)) => Self::FirstDay,
            ProposingCap::OnPosts(CapReached::PerDay(_)) => Self::PerDay,
            ProposingCap::OnStatements(CapReached::PerMinute(_)) => Self::StatementsPerMinute,
            ProposingCap::OnStatements(CapReached::FirstDay(_)) => Self::StatementsFirstDay,
            ProposingCap::OnStatements(CapReached::PerDay(_)) => Self::StatementsPerDay,
        }
    }
}

/// A **Solution** as a list shows it: the excerpt instead of the whole description, which only
/// its own page carries.
// Named `SolutionSummary` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = SolutionSummary)]
pub struct SolutionSummaryResponse {
    /// A UUIDv7, so ids sort by creation time.
    pub id: Uuid,
    /// The public number its address carries, from 1, counted apart from the Problems' numbers;
    /// never changed and never given to another Solution (ADR 0018).
    pub number: i64,
    pub name: String,
    /// The decorative part of its address, `/soluciones/<number>-<slug>`, derived from the
    /// current name: lowercase `a` to `z`, `0` to `9` and hyphens, at most 60 characters, and
    /// empty when the name leaves nothing usable (ADR 0018).
    pub slug: String,
    /// The start of the description read as one line: at most 280 characters, ending in "…"
    /// when anything was cut.
    pub excerpt: String,
    /// Its **Repository**, as its host described it when the Solution was posted.
    pub repository: RepositoryResponse,
    /// **Where to use it**: an `https` address the site never fetched; null when its poster gave
    /// nowhere.
    #[schema(required = true)]
    pub where_to_use: Option<String>,
    /// The **Member** it was posted by; null once they left the site (ADR 0017).
    #[schema(required = true)]
    pub posted_by: Option<PostedByResponse>,
    /// How many **Votes** it holds, from 0, a **Blocked** **Member's** included. They are on the
    /// Solution, whatever Problem it is listed for, and count on no Problem.
    #[schema(minimum = 0)]
    pub votes: i64,
    /// Whether the logged-in **Member** asking holds one of its **Votes**; false when nobody is
    /// logged in.
    pub voted_by_me: bool,
    /// How many **Problems** it addresses that anyone can see, from 0.
    #[schema(minimum = 0)]
    pub problem_count: i64,
    /// The one of them it was said to address first; null when there is none.
    #[schema(required = true)]
    pub first_problem: Option<FirstProblemResponse>,
    /// The **Categories** it is filed under, one to three, in the list's order: its own, whatever
    /// those of the Problems it addresses; none for a Solution posted before Solutions had them,
    /// until its poster edits it.
    pub categories: Vec<CategoryResponse>,
    /// The display form of each **Tag** it carries, at most six, alphabetical by folded form:
    /// capitals and accents do not move a Tag.
    pub tags: Vec<String>,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl SolutionSummaryResponse {
    /// Each of `solutions`, in its order, with what `cards` holds for it by its id.
    pub fn each(solutions: Vec<SolutionReadModel>, mut cards: SolutionCardsReadModel) -> Vec<Self> {
        solutions
            .into_iter()
            .map(|solution| Self::from_cards(solution, &mut cards))
            .collect()
    }

    /// The Solution `solution`, with what `cards` holds for it by its id, which it takes out: no
    /// Problem, no Category and no Tag, or no Vote, when it is not a key.
    fn from_cards(solution: SolutionReadModel, cards: &mut SolutionCardsReadModel) -> Self {
        let filing = cards.filed.remove(&solution.id).unwrap_or_default();
        let votes = cards.voted.remove(&solution.id).unwrap_or_default();
        let Some(problems) = cards.addressed.remove(&solution.id) else {
            return Self::new(solution, filing, votes, 0, None);
        };
        let first = FirstProblemResponse::new(problems.first_number, problems.first_title);
        Self::new(solution, filing, votes, problems.count, Some(first))
    }

    /// The Solution `solution`, filed as `filing` and holding `votes`, which addresses
    /// `problem_count` Problems anyone can see, the first of them `first_problem`.
    fn new(
        solution: SolutionReadModel,
        filing: SolutionFilingReadModel,
        votes: SolutionVotesReadModel,
        problem_count: i64,
        first_problem: Option<FirstProblemResponse>,
    ) -> Self {
        Self {
            id: solution.id,
            number: solution.number,
            slug: text::slug(&solution.name),
            name: solution.name,
            excerpt: text::excerpt(&solution.description),
            repository: RepositoryResponse {
                host: solution.host,
                path: solution.path,
                licence: solution.licence,
            },
            where_to_use: solution.where_to_use,
            posted_by: solution.posted_by.map(PostedByResponse::from),
            votes: votes.votes,
            voted_by_me: votes.voted_by_me,
            problem_count,
            first_problem,
            categories: filing
                .categories
                .into_iter()
                .map(CategoryResponse::from)
                .collect(),
            tags: filing.tags,
            created_at: solution.created_at,
            updated_at: solution.updated_at,
        }
    }
}

/// The **Problem** a **Solution's** card names: its title and what its address is built from.
// Named `FirstProblem` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = FirstProblem)]
pub struct FirstProblemResponse {
    /// The public number its address carries, from 1 (ADR 0018).
    pub number: i64,
    pub title: String,
    /// The decorative part of its address, as `Problem` carries it.
    pub slug: String,
}

impl FirstProblemResponse {
    fn new(number: i64, title: String) -> Self {
        Self {
            number,
            slug: text::slug(&title),
            title,
        }
    }
}

/// One page of the list of every **Solution**, and what narrowed it.
// Named `SolutionList` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = SolutionList)]
pub struct SolutionListResponse {
    #[serde(flatten)]
    pub page: Page<SolutionSummaryResponse>,
    /// The **Category** the list was narrowed by; null when it was not.
    // Sent as null rather than left out, so the contract marks both required.
    #[schema(required = true)]
    pub category: Option<CategoryResponse>,
    /// The display form of the **Tag** the list was narrowed by, whatever spelling was asked
    /// for; null when it was not.
    #[schema(required = true)]
    pub tag: Option<String>,
}

/// What a search found: one page of **Solutions** as a **Public page** shows them, best match
/// first, with the words searched.
// Named `SolutionSearchResults` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = SolutionSearchResults)]
pub struct SolutionSearchResultsResponse {
    /// `total` counts the exact matches across every page, unless `similar`.
    #[serde(flatten)]
    pub page: Page<SolutionSummaryResponse>,
    /// The words searched, as cleaned: control characters and line breaks made spaces, runs of
    /// spaces made one, the ends trimmed and cut to 100 characters. Empty when nothing was left
    /// to search.
    pub query: String,
    /// Whether `items` are similar Solutions rather than exact matches, offered when nothing
    /// matched exactly; then `total` is how many are listed, and the count of exact matches
    /// is 0.
    pub similar: bool,
}

impl SolutionSearchResultsResponse {
    /// What a search found, on the page asked for, for the words as cleaned, each Solution with
    /// what `cards` holds for it by its id. Similar Solutions are one page whatever page was
    /// asked for, with `total` the number listed, so the answer describes what it holds.
    pub fn new(
        found: SolutionSearchReadModel,
        page: PageRequest,
        query: String,
        cards: SolutionCardsReadModel,
    ) -> Self {
        let (page, solutions, total, similar) = match found {
            SolutionSearchReadModel::Matched { solutions, total } => {
                (page, solutions, total, false)
            }
            // Similar to nothing answers as a search that matched nothing, on the page asked for.
            SolutionSearchReadModel::Similar(solutions) if solutions.is_empty() => {
                (page, solutions, 0, false)
            }
            SolutionSearchReadModel::Similar(solutions) => {
                let listed = i64::try_from(solutions.len()).unwrap_or(i64::MAX);
                let one_page = PageRequest {
                    page: 1,
                    per_page: SIMILAR_SOLUTIONS_MAX,
                };
                (one_page, solutions, listed, true)
            }
        };
        let items = SolutionSummaryResponse::each(solutions, cards);
        Self {
            page: Page::new(page, items, total),
            query,
            similar,
        }
    }
}
