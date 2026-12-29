/// What an address that becomes a link begins with, in capitals or not. Only these two, so that
/// nothing typed, such as `javascript:`, can lead anywhere but to a page.
const SCHEMES: [&str; 2] = ["http://", "https://"];

/// What ends a sentence or a quotation, and so is not the end of the address before it.
const CLOSING_PUNCTUATION: [char; 10] = ['.', ',', ';', ':', '!', '?', '…', '"', '\'', '’'];

/// Each opening bracket with the one that closes it, the quotation marks that come in pairs
/// included.
const BRACKETS: [(char, char); 6] = [
    ('(', ')'),
    ('[', ']'),
    ('{', '}'),
    ('<', '>'),
    ('«', '»'),
    ('“', '”'),
];

/// A stretch of the text of a **Comment**, by how the site shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextPiece<'a> {
    /// Text shown as it is.
    Plain(&'a str),
    /// An `http://` or `https://` address, shown as it is and leading to itself.
    Link(&'a str),
}

/// The `text` of a **Comment**, as it is stored, split into its pieces, in order. Put together
/// they are `text` exactly, and none is empty.
///
/// An address runs to the next whitespace, or to a closing bracket it did not open, without the
/// punctuation at its end.
#[must_use]
pub fn text_pieces(text: &str) -> Vec<TextPiece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some((before, address, after)) = split_at_first_address(rest) {
        if !before.is_empty() {
            pieces.push(TextPiece::Plain(before));
        }
        pieces.push(TextPiece::Link(address));
        rest = after;
    }
    if !rest.is_empty() {
        pieces.push(TextPiece::Plain(rest));
    }
    pieces
}

/// What comes before the first address in `text`, the address, and what comes after it.
fn split_at_first_address(text: &str) -> Option<(&str, &str, &str)> {
    text.char_indices().find_map(|(start, _)| {
        let (before, from_here) = text.split_at(start);
        let (address, after) = from_here.split_at(address_length(from_here)?);
        Some((before, address, after))
    })
}

/// The length in bytes of the address `text` begins with, if it begins with one.
fn address_length(text: &str) -> Option<usize> {
    let scheme = SCHEMES.into_iter().find(|scheme| {
        text.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })?;
    let after_scheme = &text[scheme.len()..];
    // Every host a person shares begins with a letter or a digit, so a scheme written about, as in
    // "https://...", is no link; an IPv6 address in brackets is the one host this leaves plain.
    if !after_scheme.starts_with(char::is_alphanumeric) {
        return None;
    }
    let address = &after_scheme[..unbroken_length(after_scheme)];
    Some(scheme.len() + address.trim_end_matches(CLOSING_PUNCTUATION).len())
}

/// How many bytes of `text` come before its first whitespace or closing bracket with no opening
/// one before it.
fn unbroken_length(text: &str) -> usize {
    let mut awaited = Vec::new();
    for (position, character) in text.char_indices() {
        if character.is_whitespace() {
            return position;
        }
        if let Some((_, closing)) = BRACKETS.iter().find(|(opening, _)| *opening == character) {
            awaited.push(*closing);
        } else if BRACKETS.iter().any(|(_, closing)| *closing == character) {
            match awaited.iter().rposition(|closing| *closing == character) {
                Some(opened) => awaited.remove(opened),
                None => return position,
            };
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::TextPiece::{Link, Plain};
    use super::*;

    fn joined(pieces: &[TextPiece<'_>]) -> String {
        pieces
            .iter()
            .map(|piece| match piece {
                Plain(text) | Link(text) => *text,
            })
            .collect()
    }

    /// That the one link in `text` is `address`, with everything around it plain.
    fn assert_links_only(text: &str, address: &str) {
        let pieces = text_pieces(text);
        let links: Vec<_> = pieces
            .iter()
            .filter(|piece| matches!(piece, Link(_)))
            .collect();

        assert_eq!(links, [&Link(address)], "in {text:?}");
        assert_eq!(joined(&pieces), text);
    }

    fn assert_plain(text: &str) {
        assert_eq!(text_pieces(text), [Plain(text)]);
    }

    #[test]
    fn a_text_with_no_address_is_one_plain_piece() {
        assert_plain("Lo probé ayer.\n\nFunciona.");
    }

    #[test]
    fn an_empty_text_has_no_pieces() {
        assert_eq!(text_pieces(""), []);
    }

    #[test]
    fn an_http_and_an_https_address_are_links_between_plain_pieces() {
        assert_eq!(
            text_pieces("Mira https://example.org/mapa\ny http://example.com gracias"),
            [
                Plain("Mira "),
                Link("https://example.org/mapa"),
                Plain("\ny "),
                Link("http://example.com"),
                Plain(" gracias"),
            ]
        );
    }

    #[test]
    fn a_text_that_is_only_an_address_is_one_link() {
        assert_eq!(
            text_pieces("https://example.org"),
            [Link("https://example.org")]
        );
    }

    #[test]
    fn a_scheme_in_capitals_is_a_link_kept_as_typed() {
        assert_links_only("Https://Example.org/Mapa", "Https://Example.org/Mapa");
    }

    #[test]
    fn any_other_scheme_and_an_address_with_none_stay_plain() {
        for text in [
            "javascript:alert(1)",
            "javascript://example.org/%0Aalert(1)",
            "www.example.org",
            "example.org/mapa",
            "ftp://example.org",
            "mailto:ana@example.org",
        ] {
            assert_plain(text);
        }
    }

    #[test]
    fn a_scheme_with_no_host_after_it_stays_plain() {
        for text in [
            "https://",
            "escribe https:// antes",
            "http://.",
            "https://)",
            "https:///mapa",
        ] {
            assert_plain(text);
        }
    }

    #[test]
    fn an_ipv6_host_stays_plain() {
        assert_plain("http://[::1]:3000/mapa");
    }

    #[test]
    fn an_address_right_after_other_text_is_a_link_without_that_text() {
        assert_links_only("Mapa:https://example.org", "https://example.org");
        assert_links_only("javascript:https://example.org", "https://example.org");
    }

    #[test]
    fn two_addresses_with_only_brackets_between_them_are_two_links() {
        assert_eq!(
            text_pieces("[https://example.org](https://example.com)"),
            [
                Plain("["),
                Link("https://example.org"),
                Plain("]("),
                Link("https://example.com"),
                Plain(")"),
            ]
        );
    }

    #[test]
    fn punctuation_that_ends_a_sentence_stays_outside_the_link() {
        for end in [
            ".", ",", ";", ":", "!", "?", "...", "…", "?!", "\"", "'", "”", "’", "»", "».",
        ] {
            assert_links_only(
                &format!("Mira https://example.org/mapa{end} Gracias"),
                "https://example.org/mapa",
            );
            assert_links_only(
                &format!("https://example.org/mapa{end}"),
                "https://example.org/mapa",
            );
        }
    }

    #[test]
    fn punctuation_inside_an_address_stays_in_the_link() {
        let address = "https://example.org:8443/a,b;c/l'eau.html?q=1&r=¿ya?#!x";

        assert_links_only(address, address);
    }

    #[test]
    fn a_closing_bracket_with_no_opening_one_inside_the_address_stays_outside() {
        for (text, address) in [
            ("(https://example.org/mapa)", "https://example.org/mapa"),
            (
                "(mira https://example.org/mapa).",
                "https://example.org/mapa",
            ),
            (
                "(mira https://example.org/mapa.)",
                "https://example.org/mapa",
            ),
            ("[https://example.org]", "https://example.org"),
            ("{https://example.org}", "https://example.org"),
            ("<https://example.org>", "https://example.org"),
            ("(https://example.org/mapa)y", "https://example.org/mapa"),
            (
                "«https://example.org/mapa».Gracias",
                "https://example.org/mapa",
            ),
            (
                "“https://example.org/mapa”, dice",
                "https://example.org/mapa",
            ),
            (
                "(https://example.org/Quito_(Ecuador))",
                "https://example.org/Quito_(Ecuador)",
            ),
            ("https://example.org/a(b]c", "https://example.org/a(b"),
        ] {
            assert_links_only(text, address);
        }
    }

    #[test]
    fn a_balanced_pair_of_brackets_stays_in_the_link() {
        for address in [
            "https://example.org/Quito_(Ecuador)",
            "https://example.org/Quito_(Ecuador)/mapa",
            "https://example.org/?a[]=1&b[(c)]",
        ] {
            assert_links_only(address, address);
            assert_links_only(&format!("{address}."), address);
        }
    }

    #[test]
    fn an_address_inside_another_is_part_of_it() {
        let address = "https://example.org/web/http://example.com/mapa";

        assert_links_only(address, address);
    }

    #[test]
    fn an_address_ends_at_any_whitespace() {
        for space in [" ", "\n", "\t", "\u{a0}", "\u{3000}"] {
            assert_links_only(
                &format!("https://example.org/ñandú{space}y"),
                "https://example.org/ñandú",
            );
        }
    }

    #[test]
    fn the_pieces_put_together_are_the_text() {
        let text = "¿Ñandú? (http://a.org/ñ), [https://b.org](https://b.org)…\n\n  \
                    https:// www.c.org «HTTPS://D.org/(e)».";

        assert_eq!(joined(&text_pieces(text)), text);
    }
}
