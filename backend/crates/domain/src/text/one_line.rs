//! A text read as one line, as a title, a **Solution's** name, a **Place** and an excerpt are.

/// `text` on one line: trimmed, and every inner run of whitespace, line breaks included, made
/// one space.
#[must_use]
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitespace_at_either_end_is_dropped() {
        assert_eq!(one_line(" \t No hay agua. \n"), "No hay agua.");
    }

    #[test]
    fn every_inner_run_of_whitespace_becomes_one_space() {
        assert_eq!(
            one_line("No  hay\tagua\r\n\r\nen\u{a0}\u{3000}Quito"),
            "No hay agua en Quito"
        );
    }

    #[test]
    fn a_blank_text_becomes_empty() {
        assert_eq!(one_line(" \t\r\n\u{a0}"), "");
    }
}
