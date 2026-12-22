use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use crate::problems::infrastructure::ListOrder;

/// What the form at `/publicar` posts, and the edit form of a **Problem**. A field the form
/// leaves out is read as empty, so it is answered by the rule it then breaks.
// `category` comes once per box ticked, which axum's `Form` cannot read into a list: the route
// reads every field as a pair and builds this with `from_fields`, so it is described to the
// contract but not deserialised, and each field is marked optional by hand.
#[derive(Debug, Default, ToSchema)]
pub struct ProblemForm {
    /// "¿Cuál es el Problema?": required, at most 120 characters once cleaned.
    #[schema(required = false)]
    pub title: String,
    /// "Cuéntalo con detalle": required, at most 5,000 characters once cleaned.
    #[schema(required = false)]
    pub description: String,
    /// "¿Dónde ocurre?": the Place, in the Member's own words, at most 80 characters once
    /// cleaned; it may be empty or absent, and is then no Place.
    #[schema(required = false)]
    pub place: String,
    /// "¿De qué trata?": the slug of each **Category** ticked, the field repeated once per box.
    /// One to three are required, and "otro" goes alone; a slug the list does not hold counts
    /// as not ticked.
    #[schema(required = false)]
    pub category: Vec<String>,
    /// "Etiquetas (opcional)": the **Tags**, as typed, separated by commas; at most six once
    /// repeats are merged, each 2 to 30 letters, digits, single spaces or hyphens.
    #[schema(required = false)]
    pub tags: String,
}

impl ProblemForm {
    /// The form from its fields as the browser sent them, in order. A field other than
    /// `category` sent twice keeps its last value; a field the form does not have is ignored.
    pub fn from_fields(fields: Vec<(String, String)>) -> Self {
        let mut form = Self::default();
        for (name, value) in fields {
            match name.as_str() {
                "title" => form.title = value,
                "description" => form.description = value,
                "place" => form.place = value,
                "category" => form.category.push(value),
                "tags" => form.tags = value,
                _ => {}
            }
        }
        form
    }
}

/// What the pill of a **Problem** or of a **Solution** posts, to cast a **Vote** or withdraw
/// one.
#[derive(Debug, Deserialize, ToSchema)]
pub struct VoteForm {
    /// Where the pill was pressed, which the browser is sent back to: `lista` (the list of the
    /// post's kind, newest first), `mas-votados` (that list by **Votes**) or `inicio` (the home
    /// page). Any other value, or none, is the post's own page.
    #[serde(default, rename = "desde")]
    pub from: String,
    /// With a `desde` that names a list, the slug of the **Category** that narrows it. The browser
    /// is sent back to the list so narrowed.
    #[serde(default, rename = "categoria")]
    pub category: String,
    /// The **Tag** that narrows that list, in the same way.
    #[serde(default, rename = "etiqueta")]
    pub tag: String,
    /// The page of that list the pill was on. Anything but a number from 2 is the first.
    #[serde(default, rename = "pagina")]
    pub page: String,
}

/// The order of a list of either kind of post, beside its page.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListOrderParams {
    /// The order of the list; `newest` when left out. Any other value is a `400`.
    #[param(inline)]
    order: Option<ListOrderValue>,
}

/// What narrows the list, beside its order and its page: at most one **Category** and one
/// **Tag**, both when both are given.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListNarrowingParams {
    /// The slug of a **Category**: only the Problems filed under it, and none filed under no
    /// Category. A slug the list of Categories does not hold is a `404`.
    pub category: Option<String>,
    /// A **Tag**, in any capitals and accents: only the Problems that carry it. A Tag no
    /// visible Problem carries, or a text that could not be a Tag, is a `404`.
    pub tag: Option<String>,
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
