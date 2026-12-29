//! A text read as paragraphs, as a description and the text of a **Comment** are.

/// `text` as paragraphs: line endings made `\n`, every line trimmed at its end, two or more
/// empty lines in a row made one, and the whole trimmed.
///
/// A line keeps its leading whitespace, so indentation inside the text survives, but loses its
/// trailing whitespace, which nobody sees and would count against the limit.
#[must_use]
pub(crate) fn paragraphs(text: &str) -> String {
    let normalised = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = Vec::new();
    for line in normalised.split('\n') {
        let line = line.trim_end();
        if line.is_empty() && lines.last().is_some_and(|last| last.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    lines.join("\n").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_endings_are_made_one_kind_and_runs_of_empty_lines_one() {
        assert_eq!(
            paragraphs("\r\nUno.  \r\nDos.\rTres.\n \n\n\nCuatro.\n"),
            "Uno.\nDos.\nTres.\n\nCuatro."
        );
    }

    #[test]
    fn a_line_keeps_the_whitespace_before_and_inside_its_text() {
        assert_eq!(paragraphs("Pasos:\n  1.  llamar"), "Pasos:\n  1.  llamar");
    }

    #[test]
    fn a_blank_text_becomes_empty() {
        assert_eq!(paragraphs(" \t\r\n\u{a0}"), "");
    }
}
