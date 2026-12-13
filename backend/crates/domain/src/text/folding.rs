//! The folding of ADR 0013: lowercased, accents removed, ñ read as n.
//!
//! A **Username** is unique on its folded form, and a slug starts from the folded title (ADR
//! 0018), so both share this one definition rather than two that could drift apart. Search
//! folds in the database, with `search_fold`, and a test holds that function to this one.

/// The folded form of `text`, character by character.
#[must_use]
pub fn fold_all(text: &str) -> String {
    text.chars().map(fold).collect()
}

/// One character of the folded form: lowercased, its accent removed, ñ read as n.
///
/// Only the letters of the Spanish alphabet lose their accent; any other character outside
/// ASCII is left as it is.
pub(crate) const fn fold(character: char) -> char {
    match character {
        'á' | 'Á' => 'a',
        'é' | 'É' => 'e',
        'í' | 'Í' => 'i',
        'ó' | 'Ó' => 'o',
        'ú' | 'Ú' | 'ü' | 'Ü' => 'u',
        'ñ' | 'Ñ' => 'n',
        other => other.to_ascii_lowercase(),
    }
}
