use serde::Serialize;
use utoipa::ToSchema;

use crate::solutions::infrastructure::CheckedRepositoryReadModel;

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
    pub repository: Option<CheckedRepositoryResponse>,
}

impl From<Option<CheckedRepositoryReadModel>> for ProposalResponse {
    fn from(check: Option<CheckedRepositoryReadModel>) -> Self {
        let refusal = check
            .is_none()
            .then_some(ProposalRefusalResponse::NoUsableCheck);
        Self {
            refusal,
            repository: check.map(CheckedRepositoryResponse::from),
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

/// A public **Repository**, as its host described it when the **Member** checked it.
// Named `CheckedRepository` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = CheckedRepository)]
pub struct CheckedRepositoryResponse {
    /// The domain name of its host: `github.com`, `gitlab.com` or `codeberg.org`. With `path`
    /// after a slash, it is the Repository's address.
    pub host: String,
    /// The path the host gives it, whatever path it was asked for by.
    pub path: String,
    /// The SPDX id of the licence the host detects; null when it detects none.
    #[schema(required = true)]
    pub licence: Option<String>,
}

impl From<CheckedRepositoryReadModel> for CheckedRepositoryResponse {
    fn from(check: CheckedRepositoryReadModel) -> Self {
        Self {
            host: check.host,
            path: check.path,
            licence: check.licence,
        }
    }
}
