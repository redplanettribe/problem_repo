use crate::text::{fold, fold_all};

/// A rule of the **Username** value object that was broken (ADR 0013).
///
/// Each rule is its own variant so a page can name the rule to the person; the Spanish copy
/// for each lives in the frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UsernameError {
    /// The name has fewer than 3 characters.
    #[error("a Username must have at least 3 characters")]
    TooShort,
    /// The name has more than 20 characters.
    #[error("a Username must have at most 20 characters")]
    TooLong,
    /// The name holds a space or other whitespace.
    #[error("a Username must not contain spaces")]
    ContainsSpace,
    /// The name holds a character that is not a letter of the Spanish alphabet, a digit or `_`.
    #[error("a Username may only use letters, digits and the underscore")]
    InvalidCharacter,
    /// The name starts with a digit or `_`.
    #[error("a Username must start with a letter")]
    DoesNotStartWithLetter,
    /// The name ends with `_`.
    #[error("a Username must not end with an underscore")]
    EndsWithUnderscore,
    /// The name is reserved or contains an offensive word.
    ///
    /// Deliberately one variant for both, and the one a use case also answers for a name that
    /// is taken or retired: the person is told the name is not available, never why.
    #[error("that Username is not available")]
    NotAvailable,
}

const MIN_CHARACTERS: usize = 3;
const MAX_CHARACTERS: usize = 20;

/// Names nobody may pick, matched against the whole folded form: first the site's routes,
/// then the site's and the organisation's names, then words that would pass for a role.
///
/// Every entry is already folded (lowercase, no accents), or it could never match.
const RESERVED: &[&str] = &[
    "entrar",
    "salir",
    "perfil",
    "privacidad",
    "normas",
    "publicar",
    "miembros",
    "api",
    "problemrepository",
    "problem_repository",
    "problemrepo",
    "problem_repo",
    "problemas",
    "soluciones",
    "redplanettribe",
    "red_planet_tribe",
    "rpt",
    "admin",
    "administrador",
    "administradora",
    "moderador",
    "moderadora",
    "mod",
    "operador",
    "operadora",
    "soporte",
    "ayuda",
    "equipo",
    "oficial",
    "sistema",
    "staff",
    "root",
];

/// Words no **Username** may contain, matched anywhere inside the folded form.
///
/// Every entry is already folded. Matching anywhere also refuses some innocent names
/// (`computadora` contains one), which ADR 0013 accepts: the person is told only that the name
/// is not available and picks another. Keep the list short, and leave out a word that sits
/// inside a common name or surname: `verga` is absent because of `Vergara`.
const OFFENSIVE: &[&str] = &[
    "cabron",
    "carajo",
    "chucha",
    "gonorrea",
    "hijueputa",
    "hitler",
    "huevon",
    "idiota",
    "imbecil",
    "malparid",
    "maricon",
    "mierda",
    "nazi",
    "pendej",
    "puta",
    "puto",
    "zorra",
    "fuck",
    "nigger",
];

/// The unique name a **Member** picks on first login (GLOSSARY.md, ADR 0013).
///
/// It keeps the name exactly as typed, which is how the site shows it, beside the folded form
/// uniqueness is checked on. Two **Usernames** with the same folded form are the same
/// **Username**, so equality and hashing use the folded form alone.
#[derive(Debug, Clone)]
pub struct Username {
    as_typed: String,
    folded: String,
}

impl Username {
    /// The **Username** a person typed, if it keeps every rule and is not reserved or offensive.
    ///
    /// Nothing is trimmed or normalised: the name is kept as typed, so an accented letter must
    /// arrive as one character (a decomposed `e` + U+0301 is refused as an invalid character).
    ///
    /// Whether the name is taken by a **Member** or retired is not known here: a use case
    /// checks the store on [`Username::folded`] and answers the same
    /// [`UsernameError::NotAvailable`].
    ///
    /// # Errors
    ///
    /// The variant of the first rule `typed` breaks, checked in this order: spaces, other
    /// characters, length, the first character, the last character and, last, availability.
    pub fn new(typed: &str) -> Result<Self, UsernameError> {
        check_characters(typed)?;
        check_length(typed)?;
        check_ends(typed)?;
        let folded = fold_all(typed);
        if is_reserved(&folded) || is_offensive(&folded) {
            return Err(UsernameError::NotAvailable);
        }
        Ok(Self {
            as_typed: typed.to_owned(),
            folded,
        })
    }

    /// Rebuilds a **Username** an adapter read from storage, from the name as typed.
    ///
    /// Nothing is validated: storage only holds what [`Username::new`] accepted, and a stored
    /// **Username** must stay readable even if a rule tightens or a list grows later.
    ///
    /// The folded form is derived again here, not read from storage. Storage keeps its own copy
    /// as the uniqueness key, so a change to the folding must also rewrite the stored copies, or
    /// the two disagree (ADR 0013 calls that change hard to reverse).
    #[must_use]
    pub fn from_storage(as_typed: String) -> Self {
        let folded = fold_all(&as_typed);
        Self { as_typed, folded }
    }

    /// The name exactly as the **Member** typed it, which is how the site shows it.
    #[must_use]
    pub fn as_typed(&self) -> &str {
        &self.as_typed
    }

    /// The form uniqueness is checked on: lowercased, accents removed, ñ read as n.
    #[must_use]
    pub fn folded(&self) -> &str {
        &self.folded
    }
}

impl PartialEq for Username {
    fn eq(&self, other: &Self) -> bool {
        self.folded == other.folded
    }
}

impl Eq for Username {}

impl std::hash::Hash for Username {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.folded.hash(state);
    }
}

impl std::fmt::Display for Username {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.as_typed)
    }
}

fn check_characters(typed: &str) -> Result<(), UsernameError> {
    if typed.chars().any(char::is_whitespace) {
        return Err(UsernameError::ContainsSpace);
    }
    if typed.chars().all(is_allowed) {
        Ok(())
    } else {
        Err(UsernameError::InvalidCharacter)
    }
}

fn check_length(typed: &str) -> Result<(), UsernameError> {
    let characters = typed.chars().count();
    if characters < MIN_CHARACTERS {
        return Err(UsernameError::TooShort);
    }
    if characters > MAX_CHARACTERS {
        return Err(UsernameError::TooLong);
    }
    Ok(())
}

fn check_ends(typed: &str) -> Result<(), UsernameError> {
    if !typed.starts_with(is_letter) {
        return Err(UsernameError::DoesNotStartWithLetter);
    }
    if typed.ends_with('_') {
        return Err(UsernameError::EndsWithUnderscore);
    }
    Ok(())
}

fn is_allowed(character: char) -> bool {
    is_letter(character) || character.is_ascii_digit() || character == '_'
}

/// Whether `character` is a letter of the Spanish alphabet, in either case.
fn is_letter(character: char) -> bool {
    fold(character).is_ascii_lowercase()
}

fn is_reserved(folded: &str) -> bool {
    RESERVED.contains(&folded)
}

fn is_offensive(folded: &str) -> bool {
    OFFENSIVE.iter().any(|word| folded.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folded(typed: &str) -> Result<String, UsernameError> {
        Username::new(typed).map(|username| username.folded().to_owned())
    }

    fn refusal(typed: &str) -> Option<UsernameError> {
        Username::new(typed).err()
    }

    #[test]
    fn a_username_is_kept_exactly_as_typed() {
        let username = Username::new("José_Peña99");

        assert_eq!(username.as_ref().map(Username::as_typed), Ok("José_Peña99"));
    }

    #[test]
    fn a_username_may_use_every_letter_of_the_spanish_alphabet_in_either_case() {
        for typed in [
            "abcdefghijklm",
            "nopqrstuvwxyz",
            "ABCDEFGHIJKLM",
            "NOPQRSTUVWXYZ",
            "aáéíóúüñ",
            "AÁÉÍÓÚÜÑ",
        ] {
            assert_eq!(refusal(typed), None, "name {typed:?}");
        }
    }

    #[test]
    fn a_username_may_use_digits_and_underscores_after_its_first_letter() {
        assert_eq!(refusal("a0123456789"), None);
        assert_eq!(refusal("ana_maria_2"), None);
    }

    #[test]
    fn a_username_of_3_characters_is_accepted() {
        assert_eq!(refusal("ana"), None);
    }

    #[test]
    fn a_username_shorter_than_3_characters_is_refused_as_too_short() {
        for typed in ["", "a", "an", "ñú"] {
            assert_eq!(
                refusal(typed),
                Some(UsernameError::TooShort),
                "name {typed:?}"
            );
        }
    }

    #[test]
    fn a_username_of_20_characters_is_accepted() {
        assert_eq!(refusal("abcdefghijklmnopqrst"), None);
    }

    #[test]
    fn a_username_longer_than_20_characters_is_refused_as_too_long() {
        assert_eq!(
            refusal("abcdefghijklmnopqrstu"),
            Some(UsernameError::TooLong)
        );
    }

    #[test]
    fn the_length_of_a_username_counts_characters_so_an_accented_letter_counts_once() {
        assert_eq!(refusal("ñañ"), None);
        assert_eq!(refusal("ññññññññññññññññññññ"), None);
        assert_eq!(
            refusal("ñññññññññññññññññññññ"),
            Some(UsernameError::TooLong)
        );
    }

    #[test]
    fn a_username_with_a_space_is_refused_for_the_space() {
        for typed in ["ana maria", " ana", "ana ", "ana\tmaria", "ana\u{a0}maria"] {
            assert_eq!(
                refusal(typed),
                Some(UsernameError::ContainsSpace),
                "name {typed:?}"
            );
        }
    }

    #[test]
    fn a_username_with_a_character_outside_the_alphabet_is_refused_for_the_character() {
        for typed in [
            "ana-maria",
            "ana.maria",
            "@ana",
            "ana!",
            "françois",
            "anà",
            "straße",
            "анна",
            "ana😀",
            // A decomposed accent (e followed by U+0301) is not the letter é.
            "jose\u{301}",
            // Digits of other scripts are not digits here.
            "ana١٢٣",
        ] {
            assert_eq!(
                refusal(typed),
                Some(UsernameError::InvalidCharacter),
                "name {typed:?}"
            );
        }
    }

    #[test]
    fn a_username_that_starts_with_a_digit_is_refused_for_not_starting_with_a_letter() {
        assert_eq!(refusal("1ana"), Some(UsernameError::DoesNotStartWithLetter));
    }

    #[test]
    fn a_username_that_starts_with_an_underscore_is_refused_for_not_starting_with_a_letter() {
        assert_eq!(refusal("_ana"), Some(UsernameError::DoesNotStartWithLetter));
    }

    #[test]
    fn a_username_that_ends_with_an_underscore_is_refused_for_the_underscore() {
        assert_eq!(refusal("ana_"), Some(UsernameError::EndsWithUnderscore));
    }

    #[test]
    fn folding_lowercases_removes_accents_and_reads_n_tilde_as_n() {
        assert_eq!(folded("ÁÉÍÓÚÜÑ"), Ok("aeiouun".to_owned()));
        assert_eq!(folded("áéíóúüñ"), Ok("aeiouun".to_owned()));
        assert_eq!(folded("Ana_Maria_2"), Ok("ana_maria_2".to_owned()));
    }

    #[test]
    fn jose_with_and_without_the_accent_or_the_capital_fold_alike() {
        assert_eq!(folded("José"), Ok("jose".to_owned()));
        assert_eq!(folded("José"), folded("jose"));
    }

    #[test]
    fn pena_with_and_without_the_tilde_fold_alike() {
        assert_eq!(folded("Peña"), Ok("pena".to_owned()));
        assert_eq!(folded("Peña"), folded("pena"));
    }

    #[test]
    fn a_reserved_name_is_refused_as_not_available() {
        for typed in [
            "entrar",
            "perfil",
            "privacidad",
            "api",
            "problemrepository",
            "redplanettribe",
            "admin",
            "moderador",
        ] {
            assert_eq!(
                refusal(typed),
                Some(UsernameError::NotAvailable),
                "name {typed:?}"
            );
        }
    }

    #[test]
    fn a_reserved_name_is_matched_on_its_folded_form() {
        assert_eq!(refusal("Admín"), Some(UsernameError::NotAvailable));
        assert_eq!(refusal("ENTRAR"), Some(UsernameError::NotAvailable));
    }

    #[test]
    fn the_routes_posting_adds_are_reserved_in_any_capitals_or_accents() {
        for typed in [
            "miembros",
            "normas",
            "publicar",
            "Miembros",
            "NORMAS",
            "Publicar",
            "Míembros",
            "Nórmas",
            "Públicar",
        ] {
            assert_eq!(
                refusal(typed),
                Some(UsernameError::NotAvailable),
                "name {typed:?}"
            );
        }
    }

    #[test]
    fn a_name_that_only_contains_a_reserved_name_is_accepted() {
        assert_eq!(refusal("administra2"), None);
        assert_eq!(refusal("apicultora"), None);
    }

    #[test]
    fn a_name_containing_an_offensive_word_anywhere_is_refused_as_not_available() {
        for typed in ["mierda", "lamierda99", "x_mierda_x"] {
            assert_eq!(
                refusal(typed),
                Some(UsernameError::NotAvailable),
                "name {typed:?}"
            );
        }
    }

    #[test]
    fn a_common_surname_is_not_refused_for_a_word_inside_it() {
        assert_eq!(refusal("Vergara"), None);
    }

    #[test]
    fn an_offensive_word_is_matched_on_the_folded_form() {
        assert_eq!(refusal("MiérDa"), Some(UsernameError::NotAvailable));
        assert_eq!(refusal("elCabrón"), Some(UsernameError::NotAvailable));
    }

    #[test]
    fn a_reserved_name_and_an_offensive_name_are_refused_with_the_same_error() {
        assert_eq!(refusal("admin"), refusal("lamierda99"));
        assert_eq!(refusal("admin"), Some(UsernameError::NotAvailable));
    }

    #[test]
    fn a_name_that_breaks_a_rule_is_told_the_rule_before_being_told_it_is_not_available() {
        assert_eq!(refusal("admin_"), Some(UsernameError::EndsWithUnderscore));
    }

    #[test]
    fn two_usernames_that_differ_only_in_capitals_or_accents_are_the_same_username() {
        assert_eq!(Username::new("José").ok(), Username::new("jose").ok());
        assert_ne!(Username::new("José").ok(), Username::new("josefa").ok());
    }

    #[test]
    fn a_username_is_displayed_as_typed() {
        let username = Username::new("José");

        assert_eq!(
            username.map(|username| username.to_string()),
            Ok("José".to_owned())
        );
    }

    #[test]
    fn each_error_says_which_rule_was_broken() {
        let messages = [
            (
                UsernameError::TooShort,
                "a Username must have at least 3 characters",
            ),
            (
                UsernameError::TooLong,
                "a Username must have at most 20 characters",
            ),
            (
                UsernameError::ContainsSpace,
                "a Username must not contain spaces",
            ),
            (
                UsernameError::InvalidCharacter,
                "a Username may only use letters, digits and the underscore",
            ),
            (
                UsernameError::DoesNotStartWithLetter,
                "a Username must start with a letter",
            ),
            (
                UsernameError::EndsWithUnderscore,
                "a Username must not end with an underscore",
            ),
            (
                UsernameError::NotAvailable,
                "that Username is not available",
            ),
        ];
        for (error, message) in messages {
            assert_eq!(error.to_string(), message);
        }
    }

    #[test]
    fn a_username_rebuilt_from_storage_is_not_validated_and_still_folds() {
        let username = Username::from_storage("Admín".to_owned());

        assert_eq!(username.as_typed(), "Admín");
        assert_eq!(username.folded(), "admin");
    }
}
