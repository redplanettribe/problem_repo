use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use crate::problems::infrastructure::ListOrder;

/// What the form at `/publicar` posts. A field the form leaves out is read as empty, so it is
/// answered by the rule it then breaks.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ProblemForm {
    /// "¿Cuál es el Problema?": required, at most 120 characters once cleaned.
    #[serde(default)]
    pub title: String,
    /// "Cuéntalo con detalle": required, at most 5,000 characters once cleaned.
    #[serde(default)]
    pub description: String,
    /// "¿Dónde ocurre?": the Place, in the Member's own words, at most 80 characters once
    /// cleaned; it may be empty or absent, and is then no Place.
    #[serde(default)]
    pub place: String,
}

/// What the pill of a **Problem** posts, to cast a **Vote** or withdraw one.
#[derive(Debug, Deserialize, ToSchema)]
pub struct VoteForm {
    /// Where the pill was pressed, which the browser is sent back to: `lista` (the list,
    /// newest first) or `mas-votados` (the list by **Votes**). Any other value, or none, is the
    /// **Problem's** own page.
    #[serde(default, rename = "desde")]
    pub from: String,
}

/// The list's query parameter beside the page's.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListOrderParams {
    /// The order of the list; `newest` when left out. Any other value is a `400`.
    #[param(inline)]
    order: Option<ListOrderValue>,
}

/// How the list is ordered.
// Inlined in the contract as the parameter's own schema: utoipa registers no schema a
// parameter alone names.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum ListOrderValue {
    /// Newest first; the id breaks ties between equal timestamps.
    Newest,
    /// Most **Votes** first; equal counts go newest first, then by id.
    Votes,
}

impl From<ListOrderParams> for ListOrder {
    fn from(params: ListOrderParams) -> Self {
        match params.order {
            None | Some(ListOrderValue::Newest) => Self::Newest,
            Some(ListOrderValue::Votes) => Self::Votes,
        }
    }
}

/// A search's words, beside the page's parameters.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchParams {
    /// The words searched, read as a person types them: a quoted phrase must appear as it is,
    /// and a word after `-` must not appear. Cleaned before searching, and cut to 100
    /// characters without an error; missing, empty or only filler words find nothing.
    #[serde(default)]
    pub q: String,
}
