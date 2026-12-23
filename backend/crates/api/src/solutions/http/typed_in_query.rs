//! What was typed in a form of a **Solution**, carried back to it in the query string by a refusal,
//! under the names of the form's fields.
//!
//! The form that starts from the **Repository** searches the **Problems** as a `GET` of itself, so
//! its page reads its fields there already, and the other two forms do the same; no draft is stored
//! on the server, and the one the browser keeps needs JavaScript (ADR 0019). The request logs of Node and of the API leave the query string out.

use super::requests::{ProblemSection, TypedSolution};
use crate::http::redirect::percent_encoded;

/// The longest address a form is sent back to with what was typed. Two descriptions of 5,000 letters
/// each in Spanish, with accents and short lines, take about 20 KiB with the rest of the form. Node
/// refuses a request whose headers pass 64 KiB, the limit `NODE_OPTIONS` sets in the `Dockerfile`,
/// address, cookies and `Referer` together: a browser that sends this address whole as the `Referer`
/// of the next search, itself about as long, leaves 8 KiB for the others.
const LONGEST_ADDRESS: usize = 28 * 1024;

/// What the address ends with when a text was left out of it: the page then says how to recover it.
const INCOMPLETE: &str = "&incompleto=1";

/// The address of a form, which has a query string, with what was `typed` in it. When that would make
/// the address too long, the longest texts are left out, no more of them than needed, and the
/// address says so.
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
    let choices = in_query(choices).concat();
    let mut texts = in_query([
        ("name", typed.name.as_str()),
        ("description", &typed.description),
        ("where_to_use", &typed.where_to_use),
        ("tags", &typed.tags),
        ("problem_title", &typed.problem_title),
        ("problem_description", &typed.problem_description),
        ("problem_place", &typed.problem_place),
        ("q", &typed.searched),
    ]);
    let whole = format!("{form}{}{choices}", texts.concat());
    if whole.len() <= LONGEST_ADDRESS {
        return whole;
    }
    while let Some(longest) = (0..texts.len()).max_by_key(|&text| texts[text].len()) {
        texts.remove(longest);
        let address = format!("{form}{}{choices}{INCOMPLETE}", texts.concat());
        if address.len() <= LONGEST_ADDRESS {
            return address;
        }
    }
    // Only a body no form of the site sends has choices that long.
    format!("{form}{INCOMPLETE}")
}

/// Each of `fields` that is not empty, as it is added to a query string.
fn in_query<'a>(fields: impl IntoIterator<Item = (&'static str, &'a str)>) -> Vec<String> {
    fields
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| format!("&{name}={}", percent_encoded(value)))
        .collect()
}
