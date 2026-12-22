use time::OffsetDateTime;

use super::judged_tags::judged_tags;
use super::ports::{Editing, ProblemRepository, Revision, TagRepository};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::{
    CategoryChoice, CategoryError, NewTagCap, ProblemError, ProblemText, TagCapReached, TagError,
    Tags,
};

/// A **Member** saving the edit form of a **Problem**.
#[derive(Debug, Clone, Copy)]
pub struct EditRequest<'a> {
    /// The **Member** who edits it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The public number of the **Problem** edited (ADR 0018).
    pub number: i64,
    /// The title, as typed.
    pub title: &'a str,
    /// The description, as typed.
    pub description: &'a str,
    /// The **Place**, as typed, if the form had one.
    pub place: Option<&'a str>,
    /// The slugs of the **Categories** ticked, in any order.
    pub categories: &'a [&'a str],
    /// The **Tags**, as typed in their one field, separated by commas.
    pub tags: &'a str,
}

/// A **Problem** an edit leads back to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditedProblem {
    /// Its public number (ADR 0018).
    pub number: i64,
    /// Its title, as stored after the edit, which the slug of its address is derived from.
    pub title: String,
}

/// What became of an edit that was not refused. Either way the **Member** is told it was saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemEdited {
    /// The form was written over what was stored, and the **Problem** marked edited.
    Saved(EditedProblem),
    /// The form, once cleaned, is exactly what was stored: nothing was written and no mark set.
    Unchanged(EditedProblem),
}

/// Why a **Problem** was not edited. Nothing was written.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditProblemError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept again
    /// first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// No **Problem** the **Member** posted has the number, whoever else can see one there.
    #[error("no Problem the Member posted has that number")]
    NoProblem,
    /// The **Problem** is **Hidden**, so what a maintainer reviews does not change under them.
    #[error("the Problem is Hidden")]
    Hidden,
    /// What was typed breaks a rule of the **Problem** entity.
    #[error(transparent)]
    Refused(#[from] ProblemError),
    /// The choice of **Categories** breaks a rule (ADR 0026).
    #[error(transparent)]
    Categories(#[from] CategoryError),
    /// What was typed as **Tags** breaks a rule (ADR 0026).
    #[error(transparent)]
    Tags(#[from] TagError),
    /// The **Member** posted another **Problem** with the same title and description, as
    /// stored, that is still on the site; this is its number.
    #[error("the Member already posted this Problem")]
    Duplicate(i64),
    /// The **Tags** the edit would create pass the **Member's** cap on new Tags (spec #311).
    #[error("the cap on new Tags is reached")]
    TagCapReached(TagCapReached),
    /// The **Member** left the site while editing.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A **Member** edits the title, description, **Place**, **Categories** and **Tags** of a
/// **Problem** they posted, at `now` (spec #249, spec #311). What they send overwrites what was
/// stored, which is kept nowhere (ADR 0022).
///
/// The checks run in this order, and the first that fails answers: the Member's consent is to the
/// **Privacy notice** in force; they may write, as [`may_write`] answers; the number names a
/// **Problem** they posted; it is not **Hidden**; what they typed keeps the entity's rules, once
/// cleaned as posting cleans it, then the Categories ticked are a choice [`CategoryChoice`] accepts
/// and the Tags typed are ones [`Tags::from_field`] accepts, refused and merged ones judged as
/// posting judges them; it changes something; no other Problem they posted that is still on the
/// site has the same title and description; and the Tags that do not exist yet fit the
/// [`NewTagCap`], as for a post. The repository runs the last six in one step. A **Problem** posted
/// before Categories existed is filed under none, so its edit is refused until one is ticked.
///
/// A change to the Categories or the Tags alone is an edit and sets the edit mark. An edit
/// that changes nothing writes nothing and sets no mark, and is a success.
///
/// There is no time window, no lock once the Problem has **Votes**, and no posting cap: an
/// edit is no post (ADR 0019). The cap on new Tags holds, since the edit form would otherwise
/// be a way around it; a Tag created and taken off again still counts. The last save wins.
///
/// # Errors
///
/// [`EditProblemError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn edit_problem<M: MemberRepository, P: ProblemRepository, T: TagRepository>(
    members: &M,
    problems: &P,
    tag_pool: &T,
    request: EditRequest<'_>,
    now: OffsetDateTime,
) -> Result<ProblemEdited, EditProblemError> {
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(EditProblemError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(EditProblemError::Blocked);
    }
    let known = problems.category_slugs().await?;
    let tags = judged_tags(tag_pool, request.tags).await?;
    let judged = JudgedForm::new(&request, &known, tags);
    let revision = judged.as_ref().ok().map(JudgedForm::revision);
    let editing = problems
        .edit(
            request.number,
            member.id(),
            revision,
            now,
            &NewTagCap::at(now),
        )
        .await?;
    // A repository answers a saved edit only for a form that was judged sound, and a refusal
    // only for one that was not, so `judged` agrees with it; if one did not, nothing that breaks
    // a rule would be reported as saved, and a sound form refused is a storage failure.
    let edited = |judged: JudgedForm| EditedProblem {
        number: request.number,
        title: judged.text.title().to_owned(),
    };
    match editing {
        Editing::Edited => Ok(ProblemEdited::Saved(edited(judged?))),
        Editing::Unchanged => Ok(ProblemEdited::Unchanged(edited(judged?))),
        Editing::Refused => Err(judged.err().unwrap_or(RepositoryError.into())),
        Editing::Duplicate(number) => Err(EditProblemError::Duplicate(number)),
        Editing::TagCapReached(reached) => Err(EditProblemError::TagCapReached(reached)),
        Editing::Hidden => Err(EditProblemError::Hidden),
        Editing::NoProblem => Err(EditProblemError::NoProblem),
        Editing::NoMember => Err(EditProblemError::NoMember),
    }
}

/// The edit form, every part of it judged as posting judges it.
struct JudgedForm {
    text: ProblemText,
    categories: CategoryChoice,
    tags: Tags,
}

impl JudgedForm {
    /// The parts of `request`, the text, then the **Categories** against `known`, then the
    /// **Tags**, already judged, or the first rule one breaks.
    fn new(
        request: &EditRequest<'_>,
        known: &[String],
        tags: Result<Tags, TagError>,
    ) -> Result<Self, EditProblemError> {
        Ok(Self {
            text: ProblemText::new(request.title, request.description, request.place)?,
            categories: CategoryChoice::new(request.categories, known)?,
            tags: tags?,
        })
    }

    const fn revision(&self) -> Revision<'_> {
        Revision {
            text: &self.text,
            categories: &self.categories,
            tags: &self.tags,
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;
    use uuid::Uuid;

    use super::super::fakes::{
        IN_FORCE, InMemoryProblems, TITLE, ana, beto, betos_problem, blocked_ana, hide_the_first,
        site,
    };
    use super::super::ports::ProblemState;
    use super::super::post_problem::{PostingRequest, post_problem};
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, InMemoryOperator, NOW, address};
    use crate::problems::{CategoryError, Problem, TagError};
    use crate::reports::ReportReason;

    const DESCRIPTION: &str = "The nearest one is an hour away.";
    const NEW_TITLE: &str = "No pharmacy opens on Sundays in Guamani";

    /// A moment after Beto posted, when he edits.
    fn later() -> OffsetDateTime {
        NOW + Duration::days(3)
    }

    fn blocked_beto() -> InMemoryMembers {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        site().with_block(&address("beto"), block)
    }

    /// `member` retitling the **Problem** numbered `number` [`NEW_TITLE`], keeping the
    /// description Beto posted.
    fn request(member: &Member, number: i64) -> EditRequest<'_> {
        EditRequest {
            member,
            consent_version: IN_FORCE,
            number,
            title: NEW_TITLE,
            description: DESCRIPTION,
            place: None,
            categories: &["salud"],
            tags: "",
        }
    }

    /// Beto's own form for the **Problem** numbered 1, as he posted it.
    fn as_posted(beto: &Member) -> EditRequest<'_> {
        EditRequest {
            title: TITLE,
            ..request(beto, 1)
        }
    }

    fn edit(
        members: &InMemoryMembers,
        problems: &InMemoryProblems,
        request: EditRequest<'_>,
    ) -> Result<ProblemEdited, EditProblemError> {
        block_on(edit_problem(members, problems, problems, request, later()))
    }

    fn edited(title: &str) -> EditedProblem {
        EditedProblem {
            number: 1,
            title: title.to_owned(),
        }
    }

    /// Beto's **Problem** numbered 1, as stored now.
    fn the_first(problems: &InMemoryProblems) -> Problem {
        problems.posts()[0].problem.clone()
    }

    /// Beto posts a second **Problem**, numbered 2, titled `title`, a day after the first.
    fn beto_posts_another(problems: &InMemoryProblems, title: &str) {
        let beto = beto();
        let posting = PostingRequest {
            member: &beto,
            consent_version: IN_FORCE,
            id: Uuid::from_u128(2),
            title,
            description: DESCRIPTION,
            place: None,
            categories: &["salud"],
            tags: "",
        };
        let operator = InMemoryOperator::default();
        let posted_at = NOW + Duration::days(1);
        block_on(post_problem(
            &site(),
            problems,
            problems,
            &operator,
            posting,
            posted_at,
        ))
        .unwrap();
    }

    #[test]
    fn the_poster_edits_their_problem_which_is_stored_cleaned_and_marked_edited() {
        let beto = beto();
        let problems = betos_problem().with_vote(1, ana().id());
        let typed = EditRequest {
            title: "  No pharmacy opens\ton Sundays in Guamani ",
            description: "The nearest one\r\n\r\n\r\nis an hour away.  ",
            place: Some("  Guamaní,   Quito "),
            ..request(&beto, 1)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(NEW_TITLE))));
        let stored = the_first(&problems);
        assert_eq!(stored.title(), NEW_TITLE);
        assert_eq!(stored.description(), "The nearest one\n\nis an hour away.");
        assert_eq!(stored.place(), Some("Guamaní, Quito"));
        assert_eq!(stored.created_at(), NOW);
        assert_eq!(stored.updated_at(), later());
        assert_eq!(problems.edited_at(1), Some(later()));
        assert_eq!(problems.votes(), [(1, ana().id())]);
    }

    #[test]
    fn a_blocked_member_on_an_older_privacy_notice_hears_about_the_privacy_notice() {
        let beto = beto();
        let problems = betos_problem();
        let typed = EditRequest {
            consent_version: IN_FORCE + 1,
            ..request(&beto, 1)
        };

        let refused = edit(&blocked_beto(), &problems, typed);

        assert_eq!(refused, Err(EditProblemError::ConsentNotCurrent));
        assert_eq!(the_first(&problems).title(), TITLE);
    }

    #[test]
    fn a_blocked_member_editing_a_problem_that_is_not_theirs_hears_about_the_block() {
        let ana = ana();
        let problems = betos_problem();

        let refused = edit(&blocked_ana(), &problems, request(&ana, 1));

        assert_eq!(refused, Err(EditProblemError::Blocked));
        assert_eq!(the_first(&problems).title(), TITLE);
    }

    #[test]
    fn a_blocked_poster_edits_nothing() {
        let beto = beto();
        let problems = betos_problem();

        let refused = edit(&blocked_beto(), &problems, request(&beto, 1));

        assert_eq!(refused, Err(EditProblemError::Blocked));
        assert_eq!(problems.edited_at(1), None);
    }

    #[test]
    fn a_poster_editing_their_hidden_problem_with_a_blank_title_hears_that_it_is_hidden() {
        let beto = beto();
        let problems = betos_problem();
        hide_the_first(&problems);
        let typed = EditRequest {
            title: " ",
            ..request(&beto, 1)
        };

        let refused = edit(&site(), &problems, typed);

        assert_eq!(refused, Err(EditProblemError::Hidden));
        assert_eq!(the_first(&problems).title(), TITLE);
        assert_eq!(problems.edited_at(1), None);
    }

    #[test]
    fn each_broken_rule_of_the_entity_is_refused_with_the_error_posting_gives() {
        let beto = beto();
        let long = "a".repeat(121);
        let cases = [
            (" ", DESCRIPTION, None, ProblemError::BlankTitle),
            (long.as_str(), DESCRIPTION, None, ProblemError::TitleTooLong),
            (NEW_TITLE, "\n \n", None, ProblemError::BlankDescription),
            (
                NEW_TITLE,
                &"a".repeat(5_001),
                None,
                ProblemError::DescriptionTooLong,
            ),
            (
                NEW_TITLE,
                DESCRIPTION,
                Some(&long[..81]),
                ProblemError::PlaceTooLong,
            ),
        ];
        for (title, description, place, error) in cases {
            let problems = betos_problem();
            let typed = EditRequest {
                title,
                description,
                place,
                ..request(&beto, 1)
            };

            let refused = edit(&site(), &problems, typed);

            assert_eq!(refused, Err(EditProblemError::Refused(error)));
            assert_eq!(the_first(&problems).title(), TITLE);
            assert_eq!(problems.edited_at(1), None);
        }
    }

    #[test]
    fn an_edit_that_changes_nothing_once_cleaned_is_a_success_that_writes_nothing() {
        let beto = beto();
        let problems = betos_problem();
        let before = the_first(&problems);
        let typed = EditRequest {
            title: &format!("  {TITLE}  "),
            description: &format!("{DESCRIPTION}\r\n\r\n"),
            place: Some("   "),
            ..request(&beto, 1)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Unchanged(edited(TITLE))));
        assert_eq!(the_first(&problems), before);
        assert_eq!(problems.edited_at(1), None);
    }

    #[test]
    fn an_edit_that_changes_only_the_place_is_saved() {
        let beto = beto();
        let problems = betos_problem();
        let typed = EditRequest {
            title: TITLE,
            place: Some("Quito"),
            ..request(&beto, 1)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
        assert_eq!(the_first(&problems).place(), Some("Quito"));
        assert_eq!(problems.edited_at(1), Some(later()));
    }

    #[test]
    fn an_edit_that_changes_only_the_categories_is_saved_and_marked_edited() {
        let beto = beto();
        let problems = betos_problem();
        let typed = EditRequest {
            categories: &["educacion", "salud"],
            ..as_posted(&beto)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
        // In the list's order, whatever the order ticked.
        assert_eq!(problems.posts()[0].categories, ["salud", "educacion"]);
        assert_eq!(problems.edited_at(1), Some(later()));
        assert_eq!(the_first(&problems).updated_at(), later());
    }

    #[test]
    fn an_edit_that_changes_only_the_tags_is_saved_and_marked_edited() {
        let beto = beto();
        let problems = betos_problem();
        let typed = EditRequest {
            tags: "Farmacia, guamaní",
            ..as_posted(&beto)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
        assert_eq!(problems.posts()[0].tags, ["farmacia", "guamaní"]);
        assert_eq!(problems.edited_at(1), Some(later()));
    }

    #[test]
    fn taking_every_tag_off_is_an_edit() {
        let beto = beto();
        let problems = betos_problem();
        edit(
            &site(),
            &problems,
            EditRequest {
                tags: "farmacia",
                ..as_posted(&beto)
            },
        )
        .unwrap();
        let much_later = later() + Duration::days(1);

        let saved = block_on(edit_problem(
            &site(),
            &problems,
            &problems,
            as_posted(&beto),
            much_later,
        ));

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
        assert_eq!(problems.posts()[0].tags, Vec::<String>::new());
        assert_eq!(problems.edited_at(1), Some(much_later));
    }

    #[test]
    fn the_same_categories_and_tags_in_another_order_or_spelling_change_nothing() {
        let beto = beto();
        let problems = betos_problem();
        let filed = EditRequest {
            categories: &["salud", "educacion"],
            tags: "farmacia, guamaní",
            ..as_posted(&beto)
        };
        edit(&site(), &problems, filed).unwrap();
        let before = problems.posts();
        let edited_at = problems.edited_at(1);
        let typed = EditRequest {
            categories: &["educacion", "salud", "salud"],
            tags: " GUAMANI ,Farmacia, farmacia",
            ..as_posted(&beto)
        };

        let saved = block_on(edit_problem(
            &site(),
            &problems,
            &problems,
            typed,
            later() + Duration::days(1),
        ));

        assert_eq!(saved, Ok(ProblemEdited::Unchanged(edited(TITLE))));
        assert_eq!(problems.posts(), before);
        assert_eq!(problems.edited_at(1), edited_at);
    }

    #[test]
    fn each_broken_rule_of_the_categories_and_tags_is_refused_with_the_error_posting_gives() {
        let beto = beto();
        let cases: [(&[&str], &str, EditProblemError); 6] = [
            (&[], "", CategoryError::NoneChosen.into()),
            (&["no-such-category"], "", CategoryError::NoneChosen.into()),
            (
                &["salud", "educacion", "seguridad", "basura"],
                "",
                CategoryError::TooMany.into(),
            ),
            (
                &["otro", "salud"],
                "",
                CategoryError::OtherWithAnother.into(),
            ),
            (
                &["salud"],
                "uno,dos,tres,cuatro,cinco,seis,siete",
                TagError::TooMany.into(),
            ),
            (
                &["salud"],
                "farmacia, #Guamaní",
                TagError::OutOfShape {
                    tag: "#Guamaní".to_owned(),
                }
                .into(),
            ),
        ];
        for (categories, tags, error) in cases {
            let problems = betos_problem();
            let before = problems.posts();
            let typed = EditRequest {
                categories,
                tags,
                ..request(&beto, 1)
            };

            let refused = edit(&site(), &problems, typed);

            assert_eq!(refused, Err(error));
            assert_eq!(problems.posts(), before);
            assert_eq!(problems.edited_at(1), None);
        }
    }

    #[test]
    fn the_checks_come_in_the_order_text_categories_tags() {
        let beto = beto();
        let problems = betos_problem();
        let cases: [(&str, &[&str], EditProblemError); 3] = [
            (" ", &[], ProblemError::BlankTitle.into()),
            (NEW_TITLE, &[], CategoryError::NoneChosen.into()),
            (
                NEW_TITLE,
                &["salud"],
                TagError::OutOfShape {
                    tag: "x".to_owned(),
                }
                .into(),
            ),
        ];
        for (title, categories, error) in cases {
            let typed = EditRequest {
                title,
                categories,
                tags: "x",
                ..request(&beto, 1)
            };

            assert_eq!(edit(&site(), &problems, typed), Err(error));
        }
    }

    #[test]
    fn someone_elses_problem_and_a_hidden_one_answer_before_the_categories() {
        let beto = beto();
        let ana = ana();
        let problems = betos_problem();
        let unfiled = |member| EditRequest {
            categories: &[],
            ..request(member, 1)
        };

        let not_hers = edit(&site(), &problems, unfiled(&ana));
        hide_the_first(&problems);
        let hidden = edit(&site(), &problems, unfiled(&beto));

        assert_eq!(not_hers, Err(EditProblemError::NoProblem));
        assert_eq!(hidden, Err(EditProblemError::Hidden));
    }

    #[test]
    fn a_change_to_the_tags_alone_still_meets_the_duplicate_check_on_title_and_description() {
        let beto = beto();
        let problems = betos_problem();
        beto_posts_another(&problems, NEW_TITLE);
        let typed = EditRequest {
            tags: "farmacia",
            ..request(&beto, 1)
        };

        let refused = edit(&site(), &problems, typed);

        assert_eq!(refused, Err(EditProblemError::Duplicate(2)));
        assert_eq!(problems.posts()[0].tags, Vec::<String>::new());
    }

    #[test]
    fn an_edit_making_the_problem_another_one_the_member_posted_is_refused_with_its_number() {
        let beto = beto();
        let problems = betos_problem();
        beto_posts_another(&problems, NEW_TITLE);
        let typed = EditRequest {
            place: Some("Another place is not compared"),
            ..request(&beto, 1)
        };

        let refused = edit(&site(), &problems, typed);

        assert_eq!(refused, Err(EditProblemError::Duplicate(2)));
        assert_eq!(the_first(&problems).title(), TITLE);
        assert_eq!(problems.edited_at(1), None);
    }

    #[test]
    fn a_hidden_problem_of_the_member_still_counts_as_a_duplicate() {
        let beto = beto();
        let problems = betos_problem();
        beto_posts_another(&problems, NEW_TITLE);
        let problems = problems.with_problem(
            2,
            ProblemState::Hidden(crate::problems::Hiding::new(ReportReason::Other, "", NOW)),
        );

        let refused = edit(&site(), &problems, request(&beto, 1));

        assert_eq!(refused, Err(EditProblemError::Duplicate(2)));
    }

    #[test]
    fn the_same_text_another_member_posted_is_no_duplicate() {
        let beto = beto();
        let problems = betos_problem();
        let ana = ana();
        let posting = PostingRequest {
            member: &ana,
            consent_version: IN_FORCE,
            id: Uuid::from_u128(2),
            title: NEW_TITLE,
            description: DESCRIPTION,
            place: None,
            categories: &["salud"],
            tags: "",
        };
        let operator = InMemoryOperator::default();
        block_on(post_problem(
            &site(),
            &problems,
            &problems,
            &operator,
            posting,
            NOW,
        ))
        .unwrap();

        let saved = edit(&site(), &problems, request(&beto, 1));

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(NEW_TITLE))));
    }

    #[test]
    fn the_problem_edited_is_not_its_own_duplicate() {
        let beto = beto();
        let problems = betos_problem();
        let typed = EditRequest {
            title: TITLE,
            place: Some("Guamaní"),
            ..request(&beto, 1)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
    }

    #[test]
    fn someone_elses_problem_is_no_problem_and_stays_as_it_was() {
        let ana = ana();
        let problems = betos_problem();

        let refused = edit(&site(), &problems, request(&ana, 1));

        assert_eq!(refused, Err(EditProblemError::NoProblem));
        assert_eq!(the_first(&problems).title(), TITLE);
        assert_eq!(problems.edited_at(1), None);
    }

    #[test]
    fn a_problem_posted_by_nobody_is_no_problem() {
        let beto = beto();
        let problems = InMemoryProblems::default().with_problem(1, ProblemState::Shown);

        let refused = edit(&site(), &problems, request(&beto, 1));

        assert_eq!(refused, Err(EditProblemError::NoProblem));
        assert_eq!(problems.edited_at(1), None);
    }

    #[test]
    fn someone_elses_problem_is_no_problem_even_with_a_blank_title() {
        let ana = ana();
        let problems = betos_problem();
        let typed = EditRequest {
            title: "",
            ..request(&ana, 1)
        };

        let refused = edit(&site(), &problems, typed);

        assert_eq!(refused, Err(EditProblemError::NoProblem));
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_edits_nothing() {
        let beto = beto();
        let problems = betos_problem().without_member(beto.id());

        let refused = edit(&site(), &problems, request(&beto, 1));

        assert_eq!(refused, Err(EditProblemError::NoMember));
        assert_eq!(the_first(&problems).title(), TITLE);
    }

    /// Beto's **Problem** after he created `count` new **Tags** the day he edits, one a minute,
    /// the latest an hour before [`later`].
    fn beto_created_tags(count: i64) -> InMemoryProblems {
        (0..count).fold(betos_problem(), |problems, n| {
            let at = later() - Duration::hours(1) - Duration::minutes(n);
            problems.with_tag_created(beto().id(), at)
        })
    }

    #[test]
    fn the_twentieth_new_tag_of_a_day_is_created_by_an_edit_and_logged() {
        let beto = beto();
        let problems = beto_created_tags(19);
        let typed = EditRequest {
            tags: "farmacia",
            ..as_posted(&beto)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
        assert_eq!(problems.tags(), ["farmacia"]);
        assert_eq!(problems.tag_creations().last(), Some(&(beto.id(), later())));
    }

    #[test]
    fn the_twenty_first_new_tag_of_a_day_is_refused_with_the_hours_to_wait_and_writes_nothing() {
        let beto = beto();
        let problems = beto_created_tags(20);
        let before = problems.posts();
        let typed = EditRequest {
            tags: "farmacia, guamaní",
            ..request(&beto, 1)
        };

        let refused = edit(&site(), &problems, typed);

        // The oldest was created an hour and 19 minutes before: it leaves the day in 22 hours
        // 41 minutes.
        let Err(EditProblemError::TagCapReached(reached)) = refused else {
            panic!("{refused:?}");
        };
        assert_eq!(reached.hours(), 23);
        assert_eq!(problems.posts(), before);
        assert_eq!(problems.edited_at(1), None);
        assert!(problems.tags().is_empty());
        assert_eq!(problems.tag_creations().len(), 20);
    }

    #[test]
    fn a_member_at_the_cap_still_edits_with_tags_that_exist() {
        let beto = beto();
        let problems = beto_created_tags(20).with_tag("farmacia");
        let typed = EditRequest {
            tags: "Farmacia",
            ..as_posted(&beto)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
        assert_eq!(problems.tag_creations().len(), 20);
    }

    #[test]
    fn a_refused_tag_refuses_the_edit_naming_it_and_writes_nothing() {
        let beto = beto();
        let problems = betos_problem().with_refused_tag("pelado");
        let before = problems.posts();
        let typed = EditRequest {
            tags: "farmacia, Pelado",
            ..request(&beto, 1)
        };

        let refused = edit(&site(), &problems, typed);

        assert_eq!(
            refused,
            Err(TagError::Unavailable {
                tag: "pelado".to_owned()
            }
            .into())
        );
        assert_eq!(problems.posts(), before);
        assert_eq!(problems.edited_at(1), None);
        assert!(problems.tags().is_empty());
    }

    #[test]
    fn a_merged_tag_whose_target_has_no_row_is_free_of_the_cap_on_an_edit() {
        let beto = beto();
        // As `tag merge` of a word no Problem carries leaves it: the target has no row.
        let problems = beto_created_tags(20).with_merged_tag("farmacias", "farmacia");
        let typed = EditRequest {
            tags: "Farmacias",
            ..as_posted(&beto)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
        assert_eq!(problems.posts()[0].tags, ["farmacia"]);
        assert_eq!(problems.tags(), ["farmacia"]);
        assert_eq!(problems.tag_creations().len(), 20);
    }

    #[test]
    fn a_merged_tag_is_stored_as_its_target_free_of_the_cap_and_may_make_a_repeat() {
        let beto = beto();
        // Typed as it is too, the target is still reached by the merge, so it is free.
        let problems = beto_created_tags(20).with_merged_tag("farmacias", "farmacia");
        let typed = EditRequest {
            tags: "Farmacias, farmacia",
            ..as_posted(&beto)
        };

        let saved = edit(&site(), &problems, typed);

        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
        assert_eq!(problems.posts()[0].tags, ["farmacia"]);
        assert_eq!(problems.tags(), ["farmacia"]);
        assert_eq!(problems.tag_creations().len(), 20);
    }

    #[test]
    fn six_after_merging_pass_an_edit_and_seven_do_not() {
        let beto = beto();
        let problems = betos_problem().with_merged_tag("farmacias", "uno");
        let seven_making_six = EditRequest {
            tags: "uno, dos, tres, cuatro, cinco, seis, farmacias",
            ..as_posted(&beto)
        };
        let seven = EditRequest {
            tags: "uno, dos, tres, cuatro, cinco, seis, siete",
            ..as_posted(&beto)
        };

        let refused = edit(&site(), &problems, seven);
        let saved = edit(&site(), &problems, seven_making_six);

        assert_eq!(refused, Err(TagError::TooMany.into()));
        assert_eq!(saved, Ok(ProblemEdited::Saved(edited(TITLE))));
        assert_eq!(problems.posts()[0].tags.len(), 6);
    }

    #[test]
    fn a_tag_created_and_taken_off_again_still_counts_toward_the_day() {
        let beto = beto();
        let problems = beto_created_tags(19);
        let tagged = EditRequest {
            tags: "farmacia",
            ..as_posted(&beto)
        };
        edit(&site(), &problems, tagged).unwrap();
        let untagged = block_on(edit_problem(
            &site(),
            &problems,
            &problems,
            as_posted(&beto),
            later() + Duration::minutes(1),
        ));
        assert!(untagged.is_ok(), "{untagged:?}");
        assert!(problems.tags().is_empty());

        let again = block_on(edit_problem(
            &site(),
            &problems,
            &problems,
            EditRequest {
                tags: "farmacia",
                ..as_posted(&beto)
            },
            later() + Duration::minutes(2),
        ));

        assert!(
            matches!(again, Err(EditProblemError::TagCapReached(_))),
            "{again:?}"
        );
    }

    #[test]
    fn an_edit_that_changes_nothing_is_no_cap_matter_and_a_duplicate_answers_before_the_cap() {
        let beto = beto();
        let problems = beto_created_tags(20);
        beto_posts_another(&problems, NEW_TITLE);
        let typed = EditRequest {
            tags: "farmacia",
            ..request(&beto, 1)
        };

        let duplicate = edit(&site(), &problems, typed);
        let unchanged = edit(&site(), &problems, as_posted(&beto));

        assert_eq!(duplicate, Err(EditProblemError::Duplicate(2)));
        assert_eq!(unchanged, Ok(ProblemEdited::Unchanged(edited(TITLE))));
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let beto = beto();
        let problems = betos_problem();
        problems.fail();

        let failed = edit(&site(), &problems, request(&beto, 1));

        assert_eq!(failed, Err(EditProblemError::Repository(RepositoryError)));
    }

    #[test]
    fn a_member_repository_that_fails_is_an_error_and_writes_nothing() {
        let beto = beto();
        let problems = betos_problem();
        let members = site();
        members.fail();

        let failed = edit(&members, &problems, request(&beto, 1));

        assert_eq!(failed, Err(EditProblemError::Repository(RepositoryError)));
        assert_eq!(the_first(&problems).title(), TITLE);
    }
}
