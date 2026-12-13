use time::OffsetDateTime;
use uuid::Uuid;

use crate::text::one_line;

/// The most characters a title may have, counted after it is cleaned.
const MAX_TITLE_CHARACTERS: usize = 120;

/// The most characters a description may have, counted after it is cleaned.
const MAX_DESCRIPTION_CHARACTERS: usize = 5_000;

/// The most characters a **Place** may have, counted after it is cleaned.
const MAX_PLACE_CHARACTERS: usize = 80;

/// A rule of the **Problem** entity that was broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProblemError {
    /// The title was empty or held only whitespace.
    #[error("a Problem's title must not be blank")]
    BlankTitle,
    /// The cleaned title had more than 120 characters.
    #[error("a Problem's title must not be longer than 120 characters")]
    TitleTooLong,
    /// The description was empty or held only whitespace.
    #[error("a Problem's description must not be blank")]
    BlankDescription,
    /// The cleaned description had more than 5,000 characters.
    #[error("a Problem's description must not be longer than 5,000 characters")]
    DescriptionTooLong,
    /// The cleaned **Place** had more than 80 characters.
    #[error("a Problem's Place must not be longer than 80 characters")]
    PlaceTooLong,
}

/// What a **Member** types for a **Problem**, its title, description and **Place**, cleaned
/// and held to the entity's rules: what posting stores and what an edit writes over it, so the
/// two cannot drift.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProblemText {
    title: String,
    description: String,
    place: Option<String>,
}

impl ProblemText {
    /// The text typed, cleaned.
    ///
    /// The title and the **Place** are trimmed and every inner run of whitespace becomes one
    /// space. The description is trimmed, its line endings become `\n`, and two or more blank
    /// lines in a row become one, so a paragraph break survives and a wall of empty lines does
    /// not. A blank **Place** is no **Place**, never an empty string. Each text is counted after
    /// it is cleaned, in characters as a **Username** is, so what is refused is what would have
    /// been stored.
    ///
    /// # Errors
    ///
    /// [`ProblemError`] naming the first rule broken: a blank or too long title, a blank or too
    /// long description, or a too long **Place**.
    pub fn new(title: &str, description: &str, place: Option<&str>) -> Result<Self, ProblemError> {
        let title = one_line(title);
        if title.is_empty() {
            return Err(ProblemError::BlankTitle);
        }
        if title.chars().count() > MAX_TITLE_CHARACTERS {
            return Err(ProblemError::TitleTooLong);
        }
        let description = paragraphs(description);
        if description.is_empty() {
            return Err(ProblemError::BlankDescription);
        }
        if description.chars().count() > MAX_DESCRIPTION_CHARACTERS {
            return Err(ProblemError::DescriptionTooLong);
        }
        let place = place.map(one_line).filter(|place| !place.is_empty());
        if place
            .as_ref()
            .is_some_and(|place| place.chars().count() > MAX_PLACE_CHARACTERS)
        {
            return Err(ProblemError::PlaceTooLong);
        }
        Ok(Self {
            title,
            description,
            place,
        })
    }

    /// The title, cleaned.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The description, cleaned.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// The **Place**, cleaned, if there is one.
    #[must_use]
    pub fn place(&self) -> Option<&str> {
        self.place.as_deref()
    }

    /// Whether this text is exactly what is stored as `title`, `description` and `place`, so
    /// writing it would change nothing.
    #[must_use]
    pub fn is_stored_as(&self, title: &str, description: &str, place: Option<&str>) -> bool {
        self.title == title && self.description == description && self.place() == place
    }
}

/// A concrete need someone in the community has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    id: Uuid,
    title: String,
    description: String,
    place: Option<String>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl Problem {
    /// A new **Problem**, posted at `now`, holding its texts cleaned as [`ProblemText::new`]
    /// cleans them.
    ///
    /// The caller supplies the id and the clock reading, so the entity stays pure.
    ///
    /// The blank-title rule here is stricter than the schema's `problems_title_not_blank`.
    /// The entity rejects a title made only of Unicode whitespace (tabs, line breaks, no-break
    /// spaces), while the constraint is `btrim(title) <> ''`, and one-argument `btrim` strips
    /// spaces only, so the database accepts those titles. The entity is the gate and the
    /// constraint is the backstop: do not loosen this check to match the schema, and do not
    /// take the constraint for proof that a stored title passes this check. The schema checks
    /// no length and nothing of the description at all.
    ///
    /// # Errors
    ///
    /// [`ProblemError`] naming the first rule broken, as [`ProblemText::new`] answers it.
    pub fn new(
        id: Uuid,
        title: &str,
        description: &str,
        place: Option<&str>,
        now: OffsetDateTime,
    ) -> Result<Self, ProblemError> {
        let ProblemText {
            title,
            description,
            place,
        } = ProblemText::new(title, description, place)?;
        Ok(Self {
            id,
            title,
            description,
            place,
            created_at: now,
            updated_at: now,
        })
    }

    /// Rebuilds a **Problem** an adapter read from storage.
    ///
    /// Nothing is validated or cleaned: a stored **Problem** must stay readable as it was
    /// stored, even if it predates a rule or a rule tightens later.
    #[must_use]
    pub const fn from_storage(
        id: Uuid,
        title: String,
        description: String,
        place: Option<String>,
        created_at: OffsetDateTime,
        updated_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            title,
            description,
            place,
            created_at,
            updated_at,
        }
    }

    /// The identity of the **Problem**: a `UUIDv7` the caller of [`Problem::new`] issues, as the
    /// handler that posts one does, so ids sort by creation time. The column's default issues
    /// one too, a backstop no insert relies on.
    #[must_use]
    pub const fn id(&self) -> Uuid {
        self.id
    }

    /// The short statement of the need, on one line; never blank on a **Problem** built with
    /// [`Problem::new`].
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The need in detail, in paragraphs; never blank on a **Problem** built with
    /// [`Problem::new`].
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Where the **Problem** occurs, in the words of the **Member** who posted it, if they said.
    #[must_use]
    pub fn place(&self) -> Option<&str> {
        self.place.as_deref()
    }

    /// When the **Problem** was posted.
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// When the **Problem** last changed; equal to `created_at` until it does.
    #[must_use]
    pub const fn updated_at(&self) -> OffsetDateTime {
        self.updated_at
    }
}

/// `text` as paragraphs: line endings made `\n`, every line trimmed at its end, two or more
/// empty lines in a row made one, and the whole trimmed.
///
/// A line keeps its leading whitespace, so indentation inside the text survives, but loses its
/// trailing whitespace, which nobody sees and would count against the limit.
fn paragraphs(text: &str) -> String {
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
    use time::Duration;

    use super::*;

    const ID: Uuid = Uuid::from_u128(0x0193_a5c0_0000_7000_8000_0000_0000_0001);
    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
    const TITLE: &str = "No pharmacy opens at night in Guamani";
    const DESCRIPTION: &str = "The nearest one is an hour away.";

    fn problem(
        title: &str,
        description: &str,
        place: Option<&str>,
    ) -> Result<Problem, ProblemError> {
        Problem::new(ID, title, description, place, NOW)
    }

    fn problem_titled(title: &str) -> Result<Problem, ProblemError> {
        problem(title, DESCRIPTION, None)
    }

    fn problem_described(description: &str) -> Result<Problem, ProblemError> {
        problem(TITLE, description, None)
    }

    fn problem_at(place: &str) -> Result<Problem, ProblemError> {
        problem(TITLE, DESCRIPTION, Some(place))
    }

    #[test]
    fn a_new_problem_keeps_the_id_title_description_and_place_it_was_given() {
        let problem = problem(TITLE, DESCRIPTION, Some("Guamaní, Quito"));

        let problem = problem.as_ref();
        assert_eq!(problem.map(Problem::id), Ok(ID));
        assert_eq!(problem.map(Problem::title), Ok(TITLE));
        assert_eq!(problem.map(Problem::description), Ok(DESCRIPTION));
        assert_eq!(problem.map(Problem::place), Ok(Some("Guamaní, Quito")));
    }

    #[test]
    fn a_new_problem_is_created_and_updated_at_the_moment_it_is_posted() {
        let problem = problem_titled(TITLE);

        let problem = problem.as_ref();
        assert_eq!(problem.map(Problem::created_at), Ok(NOW));
        assert_eq!(problem.map(Problem::updated_at), Ok(NOW));
    }

    #[test]
    fn a_new_problem_trims_its_title() {
        let problem = problem_titled("  Streetlights are out \n");

        assert_eq!(
            problem.as_ref().map(Problem::title),
            Ok("Streetlights are out")
        );
    }

    #[test]
    fn a_new_problem_collapses_each_inner_run_of_whitespace_in_its_title_to_one_space() {
        let problem = problem_titled("Streetlights  are\tout\r\nsince\u{a0}\u{3000}the storm");

        assert_eq!(
            problem.as_ref().map(Problem::title),
            Ok("Streetlights are out since the storm")
        );
    }

    #[test]
    fn a_problem_with_an_empty_title_is_rejected() {
        assert_eq!(problem_titled(""), Err(ProblemError::BlankTitle));
    }

    #[test]
    fn a_problem_whose_title_is_only_whitespace_is_rejected() {
        for blank in [" ", "   ", "\t", "\n", " \t\r\n ", "\u{a0}", "\u{3000}"] {
            assert_eq!(
                problem_titled(blank),
                Err(ProblemError::BlankTitle),
                "title {blank:?}"
            );
        }
    }

    #[test]
    fn a_title_of_120_characters_is_accepted_and_one_of_121_is_rejected() {
        let title = "a".repeat(120);

        assert_eq!(
            problem_titled(&title).as_ref().map(Problem::title),
            Ok(title.as_str())
        );
        assert_eq!(
            problem_titled(&"a".repeat(121)),
            Err(ProblemError::TitleTooLong)
        );
    }

    #[test]
    fn a_title_is_counted_in_characters_not_bytes() {
        let title = "ñ".repeat(120);

        assert!(title.len() > 120);
        assert!(problem_titled(&title).is_ok());
        assert_eq!(
            problem_titled(&"ñ".repeat(121)),
            Err(ProblemError::TitleTooLong)
        );
    }

    #[test]
    fn a_title_is_counted_after_it_is_cleaned() {
        let title = format!("  {}   {}  ", "a".repeat(60), "b".repeat(59));

        assert_eq!(
            problem_titled(&title)
                .as_ref()
                .map(|problem| problem.title().chars().count()),
            Ok(120)
        );
    }

    #[test]
    fn a_new_problem_trims_its_description() {
        let problem = problem_described("\n\n  The nearest one is an hour away.  \n\n");

        assert_eq!(
            problem.as_ref().map(Problem::description),
            Ok("The nearest one is an hour away.")
        );
    }

    #[test]
    fn a_description_keeps_single_line_breaks_and_one_blank_line() {
        let description = "First line.\nSecond line.\n\nA new paragraph.";

        assert_eq!(
            problem_described(description)
                .as_ref()
                .map(Problem::description),
            Ok(description)
        );
    }

    #[test]
    fn a_description_loses_runs_of_two_or_more_blank_lines() {
        let problem = problem_described("One.\n\n\nTwo.\n \t\n\u{a0}\n\n\nThree.");

        assert_eq!(
            problem.as_ref().map(Problem::description),
            Ok("One.\n\nTwo.\n\nThree.")
        );
    }

    #[test]
    fn a_description_keeps_the_whitespace_inside_a_line_that_holds_text() {
        let description = "Steps:\n  1.  call  the city";

        assert_eq!(
            problem_described(description)
                .as_ref()
                .map(Problem::description),
            Ok(description)
        );
    }

    #[test]
    fn a_description_loses_the_whitespace_at_the_end_of_each_line() {
        let problem = problem_described("One.  \t\nTwo.\u{a0}\n \n\nThree.");

        assert_eq!(
            problem.as_ref().map(Problem::description),
            Ok("One.\nTwo.\n\nThree.")
        );
    }

    #[test]
    fn a_description_has_its_line_endings_normalised() {
        let problem = problem_described("One.\r\nTwo.\rThree.\r\n\r\n\r\n\r\nFour.");

        assert_eq!(
            problem.as_ref().map(Problem::description),
            Ok("One.\nTwo.\nThree.\n\nFour.")
        );
    }

    #[test]
    fn a_problem_with_a_blank_description_is_rejected() {
        for blank in ["", " ", "\n\n", " \t\r\n ", "\u{a0}"] {
            assert_eq!(
                problem_described(blank),
                Err(ProblemError::BlankDescription),
                "description {blank:?}"
            );
        }
    }

    #[test]
    fn a_description_of_5000_characters_is_accepted_and_one_of_5001_is_rejected() {
        assert!(problem_described(&"a".repeat(5_000)).is_ok());
        assert_eq!(
            problem_described(&"a".repeat(5_001)),
            Err(ProblemError::DescriptionTooLong)
        );
    }

    #[test]
    fn a_description_is_counted_in_characters_not_bytes() {
        assert!(problem_described(&"ñ".repeat(5_000)).is_ok());
        assert_eq!(
            problem_described(&"ñ".repeat(5_001)),
            Err(ProblemError::DescriptionTooLong)
        );
    }

    #[test]
    fn a_description_is_counted_after_it_is_cleaned() {
        // 4,997 characters of text and the 3 of "\n\n" and "\n" once cleaned: 5,000.
        let description = format!(
            "\r\n  {}\r\n\r\n\r\n\r\n{}\r\n{}  \r\n",
            "a".repeat(2_000),
            "b".repeat(2_000),
            "c".repeat(997)
        );

        assert_eq!(
            problem_described(&description)
                .as_ref()
                .map(|problem| problem.description().chars().count()),
            Ok(5_000)
        );
    }

    #[test]
    fn a_problem_may_have_no_place() {
        let problem = problem(TITLE, DESCRIPTION, None);

        assert_eq!(problem.as_ref().map(Problem::place), Ok(None));
    }

    #[test]
    fn a_blank_place_is_no_place() {
        for blank in ["", " ", "\t\n", "\u{a0}"] {
            assert_eq!(
                problem_at(blank).as_ref().map(Problem::place),
                Ok(None),
                "place {blank:?}"
            );
        }
    }

    #[test]
    fn a_place_is_cleaned_as_a_title_is() {
        let problem = problem_at("  Chillogallo,\n\n  Quito\t");

        assert_eq!(
            problem.as_ref().map(Problem::place),
            Ok(Some("Chillogallo, Quito"))
        );
    }

    #[test]
    fn a_place_of_80_characters_is_accepted_and_one_of_81_is_rejected() {
        let place = "a".repeat(80);

        assert_eq!(
            problem_at(&place).as_ref().map(Problem::place),
            Ok(Some(place.as_str()))
        );
        assert_eq!(problem_at(&"a".repeat(81)), Err(ProblemError::PlaceTooLong));
    }

    #[test]
    fn a_place_is_counted_in_characters_not_bytes() {
        assert!(problem_at(&"ñ".repeat(80)).is_ok());
        assert_eq!(problem_at(&"ñ".repeat(81)), Err(ProblemError::PlaceTooLong));
    }

    #[test]
    fn a_place_is_counted_after_it_is_cleaned() {
        let place = format!("  {}    {}  ", "a".repeat(40), "b".repeat(39));

        assert!(problem_at(&place).is_ok());
    }

    #[test]
    fn each_error_says_which_rule_was_broken() {
        assert_eq!(
            ProblemError::BlankTitle.to_string(),
            "a Problem's title must not be blank"
        );
        assert_eq!(
            ProblemError::TitleTooLong.to_string(),
            "a Problem's title must not be longer than 120 characters"
        );
        assert_eq!(
            ProblemError::BlankDescription.to_string(),
            "a Problem's description must not be blank"
        );
        assert_eq!(
            ProblemError::DescriptionTooLong.to_string(),
            "a Problem's description must not be longer than 5,000 characters"
        );
        assert_eq!(
            ProblemError::PlaceTooLong.to_string(),
            "a Problem's Place must not be longer than 80 characters"
        );
    }

    #[test]
    fn a_problem_rebuilt_from_storage_keeps_every_stored_field() {
        let updated_at = NOW + Duration::days(3);

        let problem = Problem::from_storage(
            ID,
            "Streetlights are out".to_owned(),
            "Since the storm.".to_owned(),
            Some("Quito".to_owned()),
            NOW,
            updated_at,
        );

        assert_eq!(problem.id(), ID);
        assert_eq!(problem.title(), "Streetlights are out");
        assert_eq!(problem.description(), "Since the storm.");
        assert_eq!(problem.place(), Some("Quito"));
        assert_eq!(problem.created_at(), NOW);
        assert_eq!(problem.updated_at(), updated_at);
    }

    #[test]
    fn a_problem_rebuilt_from_storage_is_neither_validated_nor_cleaned() {
        let title = format!("  {}  \t", "a".repeat(200));
        let description = format!("\r\n\r\n\r\n{}", "b".repeat(6_000));
        let place = "  ".to_owned();

        let problem = Problem::from_storage(
            ID,
            title.clone(),
            description.clone(),
            Some(place.clone()),
            NOW,
            NOW,
        );

        assert_eq!(problem.title(), title);
        assert_eq!(problem.description(), description);
        assert_eq!(problem.place(), Some(place.as_str()));
    }

    #[test]
    fn a_problem_rebuilt_from_storage_may_have_a_blank_title_and_description() {
        let problem = Problem::from_storage(ID, "  ".to_owned(), String::new(), None, NOW, NOW);

        assert_eq!(problem.title(), "  ");
        assert_eq!(problem.description(), "");
    }

    #[test]
    fn a_text_is_stored_as_what_it_cleans_to_and_not_as_anything_else() {
        let Ok(text) = ProblemText::new(&format!("  {TITLE} "), DESCRIPTION, Some(" Quito "))
        else {
            panic!("the text keeps every rule");
        };

        assert!(text.is_stored_as(TITLE, DESCRIPTION, Some("Quito")));
        assert!(!text.is_stored_as("Another title", DESCRIPTION, Some("Quito")));
        assert!(!text.is_stored_as(TITLE, "Another description.", Some("Quito")));
        assert!(!text.is_stored_as(TITLE, DESCRIPTION, None));
        assert!(!text.is_stored_as(TITLE, DESCRIPTION, Some("Guamaní")));
    }

    #[test]
    fn a_text_is_refused_by_the_rules_a_new_problem_is() {
        assert_eq!(
            ProblemText::new(" ", DESCRIPTION, None),
            Err(ProblemError::BlankTitle)
        );
        assert_eq!(
            ProblemText::new(TITLE, DESCRIPTION, Some(&"a".repeat(81))),
            Err(ProblemError::PlaceTooLong)
        );
    }
}
