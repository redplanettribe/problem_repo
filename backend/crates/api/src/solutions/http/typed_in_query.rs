//! What was typed in a form of a **Solution**, carried back to it in the query string by a refusal,
//! under the names of the form's fields.
//!
//! The form that starts from the **Repository** searches the **Problems** as a `GET` of itself, so
//! its page reads its fields there already, and the other two forms do the same; no draft is stored
//! (ADR 0019). The request logs of Node and of the API leave the query string out.

use super::requests::{ProblemSection, TypedSolution};
use crate::http::redirect::percent_encoded;

/// The longest address a form is sent back to with what was typed. Node refuses a request whose
/// headers pass 16 KiB, address, cookies and `Referer` together; a description of 5,000 letters
/// in Spanish takes about 7 KiB.
const LONGEST_ADDRESS: usize = 10 * 1024;

/// The address of a form, which has a query string, with what was `typed` in it; or with none of
/// the text when it would make the address too long: the page then says how to recover it.
pub fn with_what_was_typed(form: String, typed: &TypedSolution) -> String {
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
    let text = [
        ("name", typed.name.as_str()),
        ("description", &typed.description),
        ("where_to_use", &typed.where_to_use),
        ("tags", &typed.tags),
        ("problem_title", &typed.problem_title),
        ("problem_description", &typed.problem_description),
        ("problem_place", &typed.problem_place),
        ("q", &typed.searched),
    ];
    let whole = with_fields(form.clone(), text.into_iter().chain(choices.clone()));
    if whole.len() <= LONGEST_ADDRESS {
        return whole;
    }
    let without_the_text = with_fields(form.clone(), choices);
    // Only a body no form of the site sends has choices that long.
    if without_the_text.len() <= LONGEST_ADDRESS {
        without_the_text
    } else {
        form
    }
}

/// `address`, which has a query string, with each of `fields` that is not empty.
fn with_fields<'a>(
    mut address: String,
    fields: impl Iterator<Item = (&'static str, &'a str)>,
) -> String {
    for (name, value) in fields.filter(|(_, value)| !value.is_empty()) {
        address.push_str(&format!("&{name}={}", percent_encoded(value)));
    }
    address
}
