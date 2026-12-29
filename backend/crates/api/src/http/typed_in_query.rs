//! What a person typed in a form, carried back to it in the query string by a refusal, under the
//! names of the form's fields, so that it comes back without JavaScript. No draft is stored on the
//! server (ADR 0019), and the request logs of Node and of the API leave the query string out.

use super::redirect::percent_encoded;

/// A field of a form: its name, and what was typed or picked in it.
type Field<'a> = (&'static str, &'a str);

/// The longest address a form is sent back to with what was typed. Two descriptions of 5,000 letters
/// each in Spanish, with accents and short lines, take about 20 KiB with the rest of the form. Node
/// refuses a request whose headers pass 64 KiB, the limit `NODE_OPTIONS` sets in the `Dockerfile`,
/// address, cookies and `Referer` together: a browser that sends this address whole as the `Referer`
/// of the next search, itself about as long, leaves 8 KiB for the others.
const LONGEST_ADDRESS: usize = 28 * 1024;

/// What the address ends with when a text was left out of it: the page then says how to recover it.
const INCOMPLETE: &str = "&incompleto=1";

/// The address of a `form`, which has a query string and no fragment, with the `texts` typed in it and
/// then the `choices` made. When that would make the address too long, the longest texts are left
/// out, no more of them than needed, and the address says so.
pub fn with_typed<'a>(
    form: &str,
    texts: impl IntoIterator<Item = Field<'a>>,
    choices: impl IntoIterator<Item = Field<'a>>,
) -> String {
    let choices = in_query(choices).concat();
    let mut texts = in_query(texts);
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
fn in_query<'a>(fields: impl IntoIterator<Item = Field<'a>>) -> Vec<String> {
    fields
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, value)| format!("&{name}={}", percent_encoded(value)))
        .collect()
}
