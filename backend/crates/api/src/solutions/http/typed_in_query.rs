//! What was typed in a form of a **Solution**, carried back to it in the query string by a refusal,
//! under the names of the form's fields.
//!
//! The form that starts from the **Repository** searches the **Problems** as a `GET` of itself, so
//! its page reads its fields there already, and the other two forms do the same; the draft the browser
//! keeps needs JavaScript (ADR 0019).

use super::requests::{ProblemSection, TypedSolution};
use crate::http::typed_in_query::with_typed;

/// The address of a form, which has a query string, with what was `typed` in it, but for the longest
/// texts of one that would be too long, as [`with_typed`] says.
pub fn with_what_was_typed(form: &str, typed: &TypedSolution) -> String {
    let texts = [
        ("name", typed.name.as_str()),
        ("description", &typed.description),
        ("where_to_use", &typed.where_to_use),
        ("tags", &typed.tags),
        ("problem_title", &typed.problem_title),
        ("problem_description", &typed.problem_description),
        ("problem_place", &typed.problem_place),
        ("q", &typed.searched),
    ];
    let choices = typed
        .categories
        .iter()
        .map(|category| ("category", category.as_str()))
        .chain([
            ("problem", typed.problem.trim()),
            (
                "problem_section",
                typed.problem_section.map_or("", ProblemSection::name),
            ),
            ("filled_from", typed.filled_from.trim()),
        ]);
    with_typed(form, texts, choices)
}
