use time::OffsetDateTime;

use super::ports::{SolutionContent, SolutionEditing, SolutionRepository};
use super::solution_form::{SolutionFormError, TypedForm, judged_form};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::application::TagRepository;
use crate::problems::{NewTagCap, TagCapReached};

/// A **Member** saving the edit form of a **Solution**. It has no **Repository**, which is never
/// edited.
#[derive(Debug, Clone, Copy)]
pub struct EditSolutionRequest<'a> {
    /// The **Member** who edits it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The public number of the **Solution** edited (ADR 0018).
    pub number: i64,
    /// The name, as typed.
    pub name: &'a str,
    /// The description, as typed.
    pub description: &'a str,
    /// **Where to use it**, as typed, if the form had it.
    pub where_to_use: Option<&'a str>,
    /// The slugs of the **Categories** ticked, in any order.
    pub categories: &'a [&'a str],
    /// The **Tags**, as typed in their one field, separated by commas.
    pub tags: &'a str,
}

/// A **Solution** an edit leads back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditedSolution {
    /// Its public number (ADR 0018).
    pub number: i64,
    /// Its name, as stored after the edit, which the slug of its address is derived from.
    pub name: String,
}

/// What became of an edit that was not refused. Either way the **Member** is told it was saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolutionEdited {
    /// The form was written over what was stored, and the **Solution** marked edited.
    Saved(EditedSolution),
    /// The form, once cleaned, is exactly what was stored: nothing was written and no mark set.
    Unchanged(EditedSolution),
}

/// Why a **Solution** was not edited. Nothing was written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditSolutionError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept again
    /// first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// No **Solution** the **Member** posted has the number, whoever else can see one there.
    #[error("no Solution the Member posted has that number")]
    NoSolution,
    /// The **Solution** is **Hidden**, so what a maintainer reviews does not change under them.
    #[error("the Solution is Hidden")]
    Hidden,
    /// What was typed or ticked breaks a rule of the form.
    #[error(transparent)]
    Refused(#[from] SolutionFormError),
    /// The **Tags** the edit would create pass the **Member's** cap on new Tags (ADR 0019).
    #[error("the cap on new Tags is reached")]
    TagCapReached(TagCapReached),
    /// The **Member** left the site while editing.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A **Member** edits the name, the description, **Where to use it**, the **Categories** and the
/// **Tags** of a **Solution** they posted, at `now` (spec #333, spec #402). What they send overwrites what was stored, which is kept nowhere
/// (ADR 0022).
///
/// The checks run in this order, and the first that fails answers: the Member's consent is to the
/// **Privacy notice** in force; they may write, as [`may_write`] answers; the number names a
/// **Solution** they posted; it is not **Hidden**; what they typed keeps the rules of posting one,
/// once cleaned as posting cleans it, the Categories ticked and the Tags typed included; it changes
/// something; and the Tags that do not exist yet fit the [`NewTagCap`], as for a post. The
/// repository runs the last five in one step. A **Solution** the release before Categories posted
/// is filed under none, so its edit is refused until one is ticked.
///
/// A change to the Categories or the Tags alone is an edit and sets the edit mark.
/// An edit that changes nothing writes nothing and sets no mark, and is a success. As for a
/// **Problem**, there is no time window and no posting cap, and the last save wins. Two Solutions
/// may share a name, so no edit makes a duplicate.
///
/// # Errors
///
/// [`EditSolutionError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn edit_solution<M: MemberRepository, S: SolutionRepository, T: TagRepository>(
    members: &M,
    solutions: &S,
    tag_pool: &T,
    request: EditSolutionRequest<'_>,
    now: OffsetDateTime,
) -> Result<SolutionEdited, EditSolutionError> {
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(EditSolutionError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(EditSolutionError::Blocked);
    }
    let typed = TypedForm {
        name: request.name,
        description: request.description,
        where_to_use: request.where_to_use,
        categories: request.categories,
        tags: request.tags,
    };
    let content = judged_form(solutions, tag_pool, typed).await?;
    let editing = solutions
        .edit(
            request.number,
            member.id(),
            content.as_ref().ok(),
            now,
            &NewTagCap::at(now),
        )
        .await?;
    // A repository answers a saved edit only for a form that keeps the rules, and a refusal only
    // for one that does not, so `content` agrees with it; if one did not, nothing that breaks a
    // rule would be reported as saved, and a sound form refused is a storage failure.
    let edited = |content: SolutionContent| EditedSolution {
        number: request.number,
        name: content.text.name().to_owned(),
    };
    match editing {
        SolutionEditing::Edited => Ok(SolutionEdited::Saved(edited(content?))),
        SolutionEditing::Unchanged => Ok(SolutionEdited::Unchanged(edited(content?))),
        SolutionEditing::Refused => Err(content
            .err()
            .map_or_else(|| RepositoryError.into(), EditSolutionError::Refused)),
        SolutionEditing::TagCapReached(reached) => Err(EditSolutionError::TagCapReached(reached)),
        SolutionEditing::Hidden => Err(EditSolutionError::Hidden),
        SolutionEditing::NoSolution => Err(EditSolutionError::NoSolution),
        SolutionEditing::NoMember => Err(EditSolutionError::NoMember),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemorySolutions, a_solution_by};
    use super::super::ports::NewSolution;
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::problems::application::fakes::InMemoryProblems;
    use crate::problems::{CategoryError, Tag, TagError};
    use crate::reports::ReportReason;
    use crate::solutions::{SolutionError, WhereToUse, WhereToUseError};

    /// The version of the **Privacy notice** the fake **Members** consented to.
    const IN_FORCE: u32 = 1;

    const NEW_NAME: &str = "Mapa de farmacias";

    /// What [`a_solution_by`] typed.
    const NAME: &str = "Mapa";
    const DESCRIPTION: &str = "Shows it.";

    fn ana() -> Member {
        member(1, "ana")
    }

    fn beto() -> Member {
        member(2, "beto")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default()
            .with_login(&address("ana"), &ana())
            .with_login(&address("beto"), &beto())
    }

    fn with_blocked(name: &str) -> InMemoryMembers {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        site().with_block(&address(name), block)
    }

    /// A moment after Beto posted, when he edits.
    fn later() -> OffsetDateTime {
        NOW + Duration::days(3)
    }

    /// Beto's **Solution**, numbered 1.
    fn betos_solution() -> InMemorySolutions {
        InMemorySolutions::default().with_solution(a_solution_by(beto().id(), NOW), 1)
    }

    /// `member` renaming the **Solution** numbered 1 [`NEW_NAME`] and keeping the rest.
    fn request(member: &Member) -> EditSolutionRequest<'_> {
        EditSolutionRequest {
            member,
            consent_version: IN_FORCE,
            number: 1,
            name: NEW_NAME,
            description: DESCRIPTION,
            where_to_use: None,
            categories: &["otro"],
            tags: "",
        }
    }

    fn edit(
        members: &InMemoryMembers,
        solutions: &InMemorySolutions,
        request: EditSolutionRequest<'_>,
    ) -> Result<SolutionEdited, EditSolutionError> {
        let tag_pool = InMemoryProblems::default().with_refused_tag("groseria");
        block_on(edit_solution(
            members,
            solutions,
            &tag_pool,
            request,
            later(),
        ))
    }

    fn edited(name: &str) -> EditedSolution {
        EditedSolution {
            number: 1,
            name: name.to_owned(),
        }
    }

    /// Beto's **Solution**, as stored now.
    fn the_first(solutions: &InMemorySolutions) -> NewSolution {
        solutions.solutions()[0].0.clone()
    }

    #[test]
    fn the_poster_edits_the_text_which_is_stored_cleaned_and_marked_edited() {
        let beto = beto();
        let solutions = betos_solution();
        let before = the_first(&solutions);
        let typed = EditSolutionRequest {
            name: "  Mapa de\tfarmacias ",
            description: "One.\r\n\r\n\r\nTwo.  ",
            where_to_use: Some("Farmacias.example.org/mapa"),
            ..request(&beto)
        };

        let saved = edit(&site(), &solutions, typed);

        assert_eq!(saved, Ok(SolutionEdited::Saved(edited(NEW_NAME))));
        let stored = the_first(&solutions);
        assert_eq!(stored.content.text.name(), NEW_NAME);
        assert_eq!(stored.content.text.description(), "One.\n\nTwo.");
        assert_eq!(
            stored.content.text.where_to_use().map(WhereToUse::as_str),
            Some("https://farmacias.example.org/mapa")
        );
        assert_eq!(stored.repository, before.repository);
        assert_eq!(solutions.edited_at(1), Some(later()));
    }

    #[test]
    fn where_to_use_it_alone_is_added_changed_and_cleared() {
        let beto = beto();
        let solutions = betos_solution();
        for (typed, stored) in [
            (Some("uno.example.org"), Some("https://uno.example.org")),
            (Some("dos.example.org"), Some("https://dos.example.org")),
            (Some("  "), None),
        ] {
            let typed = EditSolutionRequest {
                name: NAME,
                where_to_use: typed,
                ..request(&beto)
            };

            let saved = edit(&site(), &solutions, typed);

            assert_eq!(saved, Ok(SolutionEdited::Saved(edited(NAME))));
            let text = the_first(&solutions).content.text;
            assert_eq!(text.where_to_use().map(WhereToUse::as_str), stored);
        }
    }

    #[test]
    fn an_edit_that_changes_nothing_once_cleaned_is_a_success_that_writes_nothing() {
        let beto = beto();
        let solutions = betos_solution();
        let before = the_first(&solutions);
        let typed = EditSolutionRequest {
            name: " Mapa  ",
            description: "Shows it.\r\n",
            where_to_use: Some(" "),
            ..request(&beto)
        };

        let saved = edit(&site(), &solutions, typed);

        assert_eq!(saved, Ok(SolutionEdited::Unchanged(edited(NAME))));
        assert_eq!(the_first(&solutions), before);
        assert_eq!(solutions.edited_at(1), None);
    }

    /// Everything is wrong at first, and each step puts right what the one before was refused
    /// for, so each refusal wins over all that come after it.
    #[test]
    fn the_first_check_that_fails_answers_and_nothing_is_written() {
        let ana = ana();
        let beto = beto();
        let everything_wrong = EditSolutionRequest {
            consent_version: IN_FORCE + 1,
            name: " ",
            ..request(&ana)
        };
        let consented = EditSolutionRequest {
            consent_version: IN_FORCE,
            ..everything_wrong
        };
        let by_the_poster = EditSolutionRequest {
            member: &beto,
            ..consented
        };
        let hidden = || betos_solution().all_hidden();
        for (members, solutions, request, expected) in [
            (
                with_blocked("ana"),
                hidden(),
                everything_wrong,
                EditSolutionError::ConsentNotCurrent,
            ),
            (
                with_blocked("ana"),
                hidden(),
                consented,
                EditSolutionError::Blocked,
            ),
            (site(), hidden(), consented, EditSolutionError::NoSolution),
            (site(), hidden(), by_the_poster, EditSolutionError::Hidden),
            (
                site(),
                betos_solution(),
                by_the_poster,
                EditSolutionError::Refused(SolutionError::BlankName.into()),
            ),
        ] {
            let before = the_first(&solutions);

            assert_eq!(edit(&members, &solutions, request), Err(expected.clone()));
            assert_eq!(the_first(&solutions), before, "{expected:?}");
            assert_eq!(solutions.edited_at(1), None, "{expected:?}");
        }
    }

    #[test]
    fn a_blocked_poster_edits_nothing() {
        let beto = beto();
        let solutions = betos_solution();

        let refused = edit(&with_blocked("beto"), &solutions, request(&beto));

        assert_eq!(refused, Err(EditSolutionError::Blocked));
        assert_eq!(solutions.edited_at(1), None);
    }

    #[test]
    fn each_broken_rule_of_the_text_is_refused_with_the_error_posting_gives() {
        let beto = beto();
        let long = "a".repeat(5_001);
        let sound = request(&beto);
        for (typed, error) in [
            (
                EditSolutionRequest {
                    name: &long[..121],
                    ..sound
                },
                SolutionError::NameTooLong,
            ),
            (
                EditSolutionRequest {
                    description: "\n \n",
                    ..sound
                },
                SolutionError::BlankDescription,
            ),
            (
                EditSolutionRequest {
                    description: &long,
                    ..sound
                },
                SolutionError::DescriptionTooLong,
            ),
            (
                EditSolutionRequest {
                    where_to_use: Some("http://example.org"),
                    ..sound
                },
                SolutionError::WhereToUse(WhereToUseError::NotHttps),
            ),
        ] {
            let solutions = betos_solution();

            let refused = edit(&site(), &solutions, typed);

            assert_eq!(refused, Err(EditSolutionError::Refused(error.into())));
            assert_eq!(the_first(&solutions).content.text.name(), NAME);
            assert_eq!(solutions.edited_at(1), None);
        }
    }

    /// The slugs of the **Categories** and the folded **Tags** of Beto's **Solution**, as stored.
    fn filing(solutions: &InMemorySolutions) -> (Vec<String>, Vec<String>) {
        let content = the_first(solutions).content;
        let folded = content.tags.as_slice().iter().map(Tag::folded);
        (
            content.categories.slugs().to_vec(),
            folded.map(str::to_owned).collect(),
        )
    }

    #[test]
    fn the_categories_and_the_tags_alone_are_an_edit_and_the_same_ones_again_are_none() {
        let beto = beto();
        let solutions = betos_solution();
        let filed = EditSolutionRequest {
            name: NAME,
            categories: &["salud", "basura"],
            tags: "Parque, agua",
            ..request(&beto)
        };
        let respelled = EditSolutionRequest {
            categories: &["basura", "salud"],
            tags: "ÁGUA, parque",
            ..filed
        };

        let saved = edit(&site(), &solutions, filed);
        let same = edit(&site(), &solutions, respelled);

        assert_eq!(saved, Ok(SolutionEdited::Saved(edited(NAME))));
        assert_eq!(same, Ok(SolutionEdited::Unchanged(edited(NAME))));
        assert_eq!(
            filing(&solutions),
            (
                vec!["basura".to_owned(), "salud".to_owned()],
                vec!["parque".to_owned(), "agua".to_owned()]
            )
        );
        assert_eq!(solutions.edited_at(1), Some(later()));
    }

    #[test]
    fn a_broken_rule_of_the_categories_or_the_tags_refuses_the_edit_and_so_does_the_cap() {
        let beto = beto();
        let sound = request(&beto);
        let none_ticked = EditSolutionRequest {
            categories: &[],
            ..sound
        };
        let refused_tag = EditSolutionRequest {
            tags: "grosería",
            ..sound
        };
        let new_tag = EditSolutionRequest {
            tags: "agua",
            ..sound
        };
        let solutions =
            betos_solution().with_tags_created(beto.id(), [later() - Duration::HOUR; 20]);
        let before = the_first(&solutions);

        let without_category = edit(&site(), &solutions, none_ticked);
        let with_a_refused_tag = edit(&site(), &solutions, refused_tag);
        let past_the_cap = edit(&site(), &solutions, new_tag);

        assert_eq!(
            without_category,
            Err(EditSolutionError::Refused(CategoryError::NoneChosen.into()))
        );
        assert_eq!(
            with_a_refused_tag,
            Err(EditSolutionError::Refused(SolutionFormError::Tags(
                TagError::Unavailable {
                    tag: "grosería".to_owned()
                }
            )))
        );
        assert!(
            matches!(past_the_cap, Err(EditSolutionError::TagCapReached(reached)) if reached.hours() == 23),
            "{past_the_cap:?}"
        );
        assert_eq!(the_first(&solutions), before);
        assert_eq!(solutions.edited_at(1), None);
    }

    #[test]
    fn a_number_no_solution_has_is_no_solution() {
        let beto = beto();
        let typed = EditSolutionRequest {
            number: 2,
            ..request(&beto)
        };

        let refused = edit(&site(), &betos_solution(), typed);

        assert_eq!(refused, Err(EditSolutionError::NoSolution));
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_edits_nothing() {
        let beto = beto();
        let solutions = betos_solution().without_member(beto.id());

        let refused = edit(&site(), &solutions, request(&beto));

        assert_eq!(refused, Err(EditSolutionError::NoMember));
        assert_eq!(the_first(&solutions).content.text.name(), NAME);
    }

    #[test]
    fn a_failure_of_storage_is_passed_on() {
        let beto = beto();
        let solutions = betos_solution();
        solutions.fail();

        let failed = edit(&site(), &solutions, request(&beto));

        assert_eq!(failed, Err(EditSolutionError::Repository(RepositoryError)));
    }
}
