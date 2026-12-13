use serde::Deserialize;
use utoipa::ToSchema;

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
