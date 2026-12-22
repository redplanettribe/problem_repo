use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

/// What the first step posts: the block "Proponer una Solución" on a Problem's page, and the page
/// that starts from the Repository.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RepositoryCheckForm {
    /// The address of the Repository as the Member pasted it, with or without its scheme. A
    /// form without the field is answered as one whose text is no address.
    #[serde(default)]
    pub repository: String,
}

/// What a form of a **Solution** posts, read: the forms below describe it to the contract, each
/// with the fields it has. A field left out is read as empty.
// `category` comes once per box ticked, which axum's `Form` cannot read into a list, so the routes
// read every field as a pair, as those of a **Problem's** form do.
#[derive(Debug, Default)]
pub struct TypedSolution {
    pub problem: String,
    pub problem_section: Option<ProblemSection>,
    pub problem_title: String,
    pub problem_description: String,
    pub problem_place: String,
    pub filled_from: String,
    pub searched: String,
    pub repository: String,
    pub name: String,
    pub description: String,
    pub where_to_use: String,
    pub categories: Vec<String>,
    pub tags: String,
}

impl TypedSolution {
    /// The form from its fields as the browser sent them, in order. A field other than `category`
    /// sent twice keeps its last value; one no form has is ignored.
    pub fn from_fields(fields: Vec<(String, String)>) -> Self {
        let mut typed = Self::default();
        for (name, value) in fields {
            match name.as_str() {
                "problem" => typed.problem = value,
                "problem_section" => typed.problem_section = ProblemSection::named(&value),
                "problem_title" => typed.problem_title = value,
                "problem_description" => typed.problem_description = value,
                "problem_place" => typed.problem_place = value,
                "filled_from" => typed.filled_from = value,
                "q" => typed.searched = value,
                "repository" => typed.repository = value,
                "name" => typed.name = value,
                "description" => typed.description = value,
                "where_to_use" => typed.where_to_use = value,
                "category" => typed.categories.push(value),
                "tags" => typed.tags = value,
                _ => {}
            }
        }
        typed
    }

    /// The slugs of the **Categories** ticked, as a use case takes them.
    pub fn categories(&self) -> Vec<&str> {
        self.categories.iter().map(String::as_str).collect()
    }

    /// Whether the **Problem** is a new one: the part of the form that asks for it says so, since it
    /// keeps the text of the fields closed. From a form that does not say, anything typed in them is
    /// a new **Problem**, and fields sent blank are as good as left out.
    pub fn has_a_new_problem(&self) -> bool {
        match self.problem_section {
            Some(ProblemSection::New) => true,
            Some(ProblemSection::Search) => false,
            None => [
                &self.problem_title,
                &self.problem_description,
                &self.problem_place,
            ]
            .iter()
            .any(|typed| !typed.trim().is_empty()),
        }
    }

    /// The **Problem** picked on the site, as typed; none when the form says that a new one is
    /// written in its place, which keeps the one picked before.
    pub fn picked_problem(&self) -> &str {
        if self.problem_section == Some(ProblemSection::New) {
            ""
        } else {
            self.problem.trim()
        }
    }
}

/// Which part of the form asks for the **Problem**: the other keeps what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemSection {
    /// The fields of a new one.
    New,
    /// The search of those on the site.
    Search,
}

impl ProblemSection {
    fn named(name: &str) -> Option<Self> {
        [Self::New, Self::Search]
            .into_iter()
            .find(|section| section.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Search => "search",
        }
    }
}

/// What the form "Proponer una Solución", the second step, posts.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "it describes the body in the contract; the route reads a `TypedSolution`"
)]
pub struct SolutionForm {
    /// The address of the Repository, as the first step's `Location` carries it in
    /// `repositorio`, or in any form the first step accepts. It only finds the Member's check
    /// of it: what is stored of the Repository is what its host answered then.
    #[schema(required = false)]
    pub repository: String,
    /// The name: at most 120 characters, once cleaned.
    #[schema(required = false)]
    pub name: String,
    /// The description: at most 5,000 characters, once cleaned.
    #[schema(required = false)]
    pub description: String,
    /// Where to use it: blank or missing for nowhere, or an address on a domain name, `https`
    /// or with no scheme, of at most 200 characters.
    #[schema(required = false)]
    pub where_to_use: String,
    /// "¿De qué trata?": the slug of each **Category** ticked, the field repeated once per box.
    /// One to three are required, and "otro" goes alone; a slug the list does not hold counts as
    /// not ticked.
    #[schema(required = false)]
    pub category: Vec<String>,
    /// The **Tags**, as typed, separated by commas; at most six once repeats are merged, each 2 to
    /// 30 letters, digits, single spaces or hyphens. Empty or missing is none.
    #[schema(required = false)]
    pub tags: String,
}

/// What the second step of posting a Solution that starts from its Repository posts: the form of
/// the second step on a Problem's page, and the Problem: the number of one on the site, or the
/// title, the description and the Place of a new one. `problem_section` says which when both are sent.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "it describes the body in the contract; the route reads a `TypedSolution`"
)]
pub struct StandaloneSolutionForm {
    /// The public number of the one Problem it addresses, from 1. Blank, missing, or no number the
    /// site gives, it is no Problem chosen.
    #[schema(required = false)]
    pub problem: String,
    /// Which of the two the form shows: `new`, the fields of a new Problem, and `problem` is
    /// ignored; or `search`, the search of those on the site, and the fields of a new one are. What
    /// is ignored travels back to the form with the rest. Missing or anything else, a new Problem is
    /// told by its fields, and one beside `problem` is refused.
    #[schema(required = false)]
    pub problem_section: String,
    /// The title of a new Problem, posted with the Solution and addressed by it, filed under the
    /// same Categories and carrying the same Tags: at most 120 characters, once cleaned. Required
    /// when `problem_section` is `new`, or, with none, when any field of a new Problem is filled in:
    /// the three blank or missing are then no new Problem.
    #[schema(required = false)]
    pub problem_title: String,
    /// The description of the new Problem, required with its title: at most 5,000 characters, once
    /// cleaned.
    #[schema(required = false)]
    pub problem_description: String,
    /// The Place of the new Problem: at most 80 characters, once cleaned; blank or missing for none.
    #[schema(required = false)]
    pub problem_place: String,
    /// The public number of the Problem whose Categories and Tags the form was last filled in with,
    /// which only travels back to the form, so that it does not fill them in twice.
    #[schema(required = false)]
    pub filled_from: String,
    /// The words last searched for that Problem, which only travel back to the form.
    #[schema(required = false)]
    pub q: String,
    /// The address of the Repository, as in `SolutionForm`.
    #[schema(required = false)]
    pub repository: String,
    /// The name: at most 120 characters, once cleaned.
    #[schema(required = false)]
    pub name: String,
    /// The description: at most 5,000 characters, once cleaned.
    #[schema(required = false)]
    pub description: String,
    /// Where to use it, as in `SolutionForm`.
    #[schema(required = false)]
    pub where_to_use: String,
    /// "¿De qué trata?": the slug of each **Category** ticked, the field repeated once per box.
    /// One to three are required, and "otro" goes alone; a slug the list does not hold counts as
    /// not ticked.
    #[schema(required = false)]
    pub category: Vec<String>,
    /// The **Tags**, as typed, separated by commas; at most six once repeats are merged, each 2 to
    /// 30 letters, digits, single spaces or hyphens. Empty or missing is none.
    #[schema(required = false)]
    pub tags: String,
}

/// What the block on a Solution's page posts, which says that it addresses another Problem.
#[derive(Debug, Deserialize, ToSchema)]
pub struct AddressForm {
    /// The public number of the Problem, from 1. Blank, missing, or no number the site gives, it
    /// is no Problem chosen.
    #[serde(default)]
    pub problem: String,
}

/// What the edit form of a Solution posts. The Repository is never edited, so the form has no
/// field for it, and one sent all the same is ignored.
#[derive(ToSchema)]
#[expect(
    dead_code,
    reason = "it describes the body in the contract; the route reads a `TypedSolution`"
)]
pub struct SolutionEditForm {
    /// The name: at most 120 characters, once cleaned.
    #[schema(required = false)]
    pub name: String,
    /// The description: at most 5,000 characters, once cleaned.
    #[schema(required = false)]
    pub description: String,
    /// Where to use it: blank or missing clears it, or an address on a domain name, `https` or
    /// with no scheme, of at most 200 characters.
    #[schema(required = false)]
    pub where_to_use: String,
    /// "¿De qué trata?": the slug of each **Category** ticked, the field repeated once per box.
    /// One to three are required, and "otro" goes alone; a slug the list does not hold counts as
    /// not ticked.
    #[schema(required = false)]
    pub category: Vec<String>,
    /// The **Tags**, as typed, separated by commas; at most six once repeats are merged, each 2 to
    /// 30 letters, digits, single spaces or hyphens. Empty or missing is none.
    #[schema(required = false)]
    pub tags: String,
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

/// What narrows the list of every **Solution**, beside its order and its page: at most one
/// **Category** and one **Tag**, both when both are given.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SolutionListParams {
    /// The slug of a **Category**: only the Solutions filed under it, and none filed under no
    /// Category. A slug the list of Categories does not hold is a `404`.
    pub category: Option<String>,
    /// A **Tag**, in any capitals and accents: only the Solutions that carry it. A Tag no
    /// Solution anyone can see carries, or a text that could not be a Tag, is a `404`.
    pub tag: Option<String>,
}
