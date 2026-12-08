use time::OffsetDateTime;
use uuid::Uuid;

/// A rule of the **Problem** entity that was broken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProblemError {
    /// The title was empty or held only whitespace.
    #[error("a Problem's title must not be blank")]
    BlankTitle,
}

/// A concrete need someone in the community has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    id: Uuid,
    title: String,
    description: String,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl Problem {
    /// A new **Problem**, posted at `now`.
    ///
    /// The caller supplies the id and the clock reading, so the entity stays pure.
    ///
    /// The blank-title rule here is stricter than the schema's `problems_title_not_blank`.
    /// The entity rejects a title made only of Unicode whitespace (tabs, line breaks, no-break
    /// spaces), while the constraint is `btrim(title) <> ''`, and one-argument `btrim` strips
    /// spaces only, so the database accepts those titles. The entity is the gate and the
    /// constraint is the backstop: do not loosen this check to match the schema, and do not
    /// take the constraint for proof that a stored title passes this check.
    ///
    /// # Errors
    ///
    /// [`ProblemError::BlankTitle`] when `title` is empty or holds only whitespace.
    pub fn new(
        id: Uuid,
        title: String,
        description: String,
        now: OffsetDateTime,
    ) -> Result<Self, ProblemError> {
        if title.trim().is_empty() {
            return Err(ProblemError::BlankTitle);
        }
        Ok(Self {
            id,
            title,
            description,
            created_at: now,
            updated_at: now,
        })
    }

    /// Rebuilds a **Problem** an adapter read from storage.
    ///
    /// Nothing is validated: storage only holds what [`Problem::new`] or the schema's own
    /// constraints already accepted, and a stored **Problem** must stay readable even if a
    /// rule tightens later.
    #[must_use]
    pub const fn from_storage(
        id: Uuid,
        title: String,
        description: String,
        created_at: OffsetDateTime,
        updated_at: OffsetDateTime,
    ) -> Self {
        Self {
            id,
            title,
            description,
            created_at,
            updated_at,
        }
    }

    /// The identity of the **Problem**; storage issues `UUIDv7`s, so ids sort by creation time.
    #[must_use]
    pub const fn id(&self) -> Uuid {
        self.id
    }

    /// The short statement of the need; never blank on a **Problem** built with [`Problem::new`].
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The need in detail; it may be empty.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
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

#[cfg(test)]
mod tests {
    use time::Duration;

    use super::*;

    const ID: Uuid = Uuid::from_u128(0x0193_a5c0_0000_7000_8000_0000_0000_0001);
    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn problem_titled(title: &str) -> Result<Problem, ProblemError> {
        Problem::new(
            ID,
            title.to_owned(),
            "The nearest one is an hour away.".to_owned(),
            NOW,
        )
    }

    #[test]
    fn a_new_problem_keeps_the_id_title_and_description_it_was_given() {
        let problem = problem_titled("No pharmacy opens at night in Guamani");

        let problem = problem.as_ref();
        assert_eq!(problem.map(Problem::id), Ok(ID));
        assert_eq!(
            problem.map(Problem::title),
            Ok("No pharmacy opens at night in Guamani")
        );
        assert_eq!(
            problem.map(Problem::description),
            Ok("The nearest one is an hour away.")
        );
    }

    #[test]
    fn a_new_problem_is_created_and_updated_at_the_moment_it_is_posted() {
        let problem = problem_titled("No pharmacy opens at night in Guamani");

        let problem = problem.as_ref();
        assert_eq!(problem.map(Problem::created_at), Ok(NOW));
        assert_eq!(problem.map(Problem::updated_at), Ok(NOW));
    }

    #[test]
    fn a_new_problem_keeps_its_title_as_written_without_trimming_it() {
        let problem = problem_titled("  Streetlights are out  ");

        assert_eq!(
            problem.as_ref().map(Problem::title),
            Ok("  Streetlights are out  ")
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
    fn a_problem_may_have_an_empty_description() {
        let problem = Problem::new(ID, "Streetlights are out".to_owned(), String::new(), NOW);

        assert_eq!(problem.as_ref().map(Problem::description), Ok(""));
    }

    #[test]
    fn the_blank_title_error_says_which_rule_was_broken() {
        assert_eq!(
            ProblemError::BlankTitle.to_string(),
            "a Problem's title must not be blank"
        );
    }

    #[test]
    fn a_problem_rebuilt_from_storage_keeps_every_stored_field() {
        let updated_at = NOW + Duration::days(3);

        let problem = Problem::from_storage(
            ID,
            "Streetlights are out".to_owned(),
            "Since the storm.".to_owned(),
            NOW,
            updated_at,
        );

        assert_eq!(problem.id(), ID);
        assert_eq!(problem.title(), "Streetlights are out");
        assert_eq!(problem.description(), "Since the storm.");
        assert_eq!(problem.created_at(), NOW);
        assert_eq!(problem.updated_at(), updated_at);
    }

    #[test]
    fn a_problem_rebuilt_from_storage_is_not_validated() {
        let problem = Problem::from_storage(ID, "  ".to_owned(), String::new(), NOW, NOW);

        assert_eq!(problem.title(), "  ");
    }
}
