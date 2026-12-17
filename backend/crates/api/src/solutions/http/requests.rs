use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

/// What the block "Proponer una Solución" on a Problem's page posts.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RepositoryCheckForm {
    /// The address of the Repository as the Member pasted it, with or without its scheme. A
    /// form without the field is answered as one whose text is no address.
    #[serde(default)]
    pub repository: String,
}

/// What the form "Proponer una Solución", the second step, posts.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SolutionForm {
    /// The address of the Repository, as the first step's `Location` carries it in
    /// `repositorio`, or in any form the first step accepts. It only finds the Member's check
    /// of it: what is stored of the Repository is what its host answered then.
    #[serde(default)]
    pub repository: String,
    /// The name: at most 120 characters, once cleaned.
    #[serde(default)]
    pub name: String,
    /// The description: at most 5,000 characters, once cleaned.
    #[serde(default)]
    pub description: String,
    /// Where to use it: blank or missing for nowhere, or an address on a domain name, `https`
    /// or with no scheme, of at most 200 characters.
    #[serde(default)]
    pub where_to_use: String,
}

/// What the edit form of a Solution posts. The Repository is never edited, so the form has no
/// field for it, and one sent all the same is ignored.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SolutionEditForm {
    /// The name: at most 120 characters, once cleaned.
    #[serde(default)]
    pub name: String,
    /// The description: at most 5,000 characters, once cleaned.
    #[serde(default)]
    pub description: String,
    /// Where to use it: blank or missing clears it, or an address on a domain name, `https` or
    /// with no scheme, of at most 200 characters.
    #[serde(default)]
    pub where_to_use: String,
}

/// Which **Repository** the second step of proposing is about.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProposalParams {
    /// The address of the Repository, as the first step's `Location` carries it in
    /// `repositorio`, or in any form the first step accepts. Missing, or no address on an
    /// accepted host, it is one with no usable check.
    #[serde(default)]
    pub repository: String,
}

/// What narrows the list of every **Solution**, beside its page: at most one **Category**.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SolutionListParams {
    /// The slug of a **Category**: only the Solutions that address at least one Problem anyone
    /// can see that is filed under it. A slug the list of Categories does not hold is a `404`.
    pub category: Option<String>,
}
