use domain::solutions::application::ProposingState;
use domain::text;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::http::posted_by::PostedByResponse;
use crate::http::wait::WaitResponse;
use crate::problems::AddressedProblemReadModel;
use crate::solutions::infrastructure::{CheckedRepositoryReadModel, SolutionReadModel};

/// What the second step of proposing a **Solution** shows: the **Repository** the **Member**
/// checked, or why they must go back to the first step. Exactly one of the two is null.
// Named `Proposal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Proposal)]
pub struct ProposalResponse {
    /// Why the Member must check the Repository again, or null when they need not.
    // Sent as null rather than left out, so the contract marks both required.
    #[schema(required = true)]
    pub refusal: Option<ProposalRefusalResponse>,
    /// The Repository, as its host described it to this Member; null when there is no usable
    /// check.
    #[schema(required = true)]
    pub repository: Option<RepositoryResponse>,
}

impl From<Option<CheckedRepositoryReadModel>> for ProposalResponse {
    fn from(check: Option<CheckedRepositoryReadModel>) -> Self {
        let refusal = check
            .is_none()
            .then_some(ProposalRefusalResponse::NoUsableCheck);
        Self {
            refusal,
            repository: check.map(RepositoryResponse::from),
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
}

impl SolutionResponse {
    /// The Solution `solution`, which addresses `problems`, in their order.
    pub fn new(solution: SolutionReadModel, problems: Vec<AddressedProblemReadModel>) -> Self {
        Self {
            description: solution.description.clone(),
            posted_by_me: solution.posted_by_me,
            hidden: solution.hidden,
            edited_at: solution.edited_at,
            problems: problems
                .into_iter()
                .map(AddressedProblemResponse::from)
                .collect(),
            summary: SolutionSummaryResponse::from(solution),
        }
    }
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
    /// Every Solution anyone can see that addresses the Problem, the one it was said of first
    /// leading.
    pub solutions: Vec<SolutionSummaryResponse>,
    /// Whether the **Member** asking may propose another; null when nobody is logged in, and on a
    /// **Hidden** Problem, which nobody may propose one for.
    #[schema(required = true)]
    pub proposing: Option<ProposingStateResponse>,
}

impl ProblemSolutionsResponse {
    /// The Solutions `solutions`, in their order, read by a Member in the state `proposing`.
    pub fn new(solutions: Vec<SolutionReadModel>, proposing: Option<ProposingState>) -> Self {
        Self {
            proposing: proposing.map(ProposingStateResponse::from),
            solutions: solutions
                .into_iter()
                .map(SolutionSummaryResponse::from)
                .collect(),
        }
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
        };
        Self { refusal, wait }
    }
}

/// Why the **Member** asking may propose no **Solution** now. A block is answered first, as the
/// first step checks it first.
// Named `ProposingRefusal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ProposingRefusal)]
pub enum ProposingRefusalResponse {
    /// The Member is Blocked, and may write to the Operator if they think it a mistake.
    Blocked,
    /// The Member checked 20 Repositories in the last day.
    ChecksUsedUp,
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
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// RFC 3339.
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

impl From<SolutionReadModel> for SolutionSummaryResponse {
    fn from(solution: SolutionReadModel) -> Self {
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
            created_at: solution.created_at,
            updated_at: solution.updated_at,
        }
    }
}
