use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::judged_tags::judged_tags;
use super::ports::{Posting, ProblemRepository};
use crate::members::Member;
use crate::members::application::{
    MemberRepository, OperatorEmail, OperatorEmailSender, RepositoryError, may_write,
};
use crate::problems::{
    CapReached, CategoryChoice, CategoryError, NewTagCap, PostKind, PostingCap, PostingCaps,
    Problem, ProblemError, TagCapReached, TagError,
};

/// How long after a **Member** posts a **Problem** the same one posted again is taken for the
/// same form sent twice, as by a second click on a slow connection, and answered as a success
/// that leads to the first (ADR 0019). Later, it is refused as a duplicate.
pub const REPEAT_WINDOW: Duration = Duration::minutes(10);

/// A **Member** posting the form of a **Problem**.
#[derive(Debug, Clone, Copy)]
pub struct PostingRequest<'a> {
    /// The **Member** who posts it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The id the new **Problem** takes, issued by the caller.
    pub id: Uuid,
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

/// A **Problem** on the site that a post leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostedProblem {
    /// Its public number (ADR 0018).
    pub number: i64,
    /// Its title, as stored, which the slug of its address is derived from.
    pub title: String,
}

/// What became of a post that was not refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemPosted {
    /// The **Problem** was stored.
    Stored(PostedProblem),
    /// The **Problem** was stored and filled this site-wide cap: posting is closed for
    /// everyone until the window rolls over, and the **Operator** was told.
    StoredFillingSiteCap(PostedProblem, PostingCap),
    /// The **Member** posted the same **Problem** within the [`REPEAT_WINDOW`]; nothing was
    /// stored, and this is the first one.
    Repeat(PostedProblem),
}

/// Why a **Problem** was not posted. Nothing was stored.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PostProblemError {
    /// The **Member**'s consent is to an older **Privacy notice**, which they must accept
    /// again first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// What was typed breaks a rule of the **Problem** entity.
    #[error(transparent)]
    Refused(#[from] ProblemError),
    /// The choice of **Categories** breaks a rule (ADR 0026).
    #[error(transparent)]
    Categories(#[from] CategoryError),
    /// What was typed as **Tags** breaks a rule (ADR 0026).
    #[error(transparent)]
    Tags(#[from] TagError),
    /// The **Member** already posted the same **Problem** before the [`REPEAT_WINDOW`]; this
    /// is its number.
    #[error("the Member already posted this Problem")]
    Duplicate(i64),
    /// A cap of the whole site or of the **Member** is reached (ADR 0019).
    #[error("a posting cap is reached")]
    CapReached(CapReached),
    /// The **Tags** the post would create pass the **Member's** cap on new Tags (spec #311).
    #[error("the cap on new Tags is reached")]
    TagCapReached(TagCapReached),
    /// The **Member** left the site while posting.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A **Member** posts a **Problem** at `now` (spec #202), which appears on the site at once.
///
/// The checks run in this order, and the first that fails answers: the Member's consent is to the
/// Privacy notice in force; they may write, as [`may_write`] answers; what they typed keeps the
/// entity's rules, once cleaned, the title's, the description's and the **Place's** in that order;
/// the **Categories** ticked are a choice [`CategoryChoice`] accepts, a slug the list does not hold
/// counting as not ticked; the **Tags** typed are ones [`Tags::from_field`] accepts, none at all
/// included, once a refused one has refused the form and each merged one is followed to its target
/// (spec #311), so a merged one may make a repeat; and they have not already posted a **Problem**
/// with the same title and description, as stored, that is still on the site, a **Hidden** one
/// included. Such a Problem posted within the [`REPEAT_WINDOW`] is answered as
/// [`ProblemPosted::Repeat`], and an older one as [`PostProblemError::Duplicate`]. The **Place** is
/// not compared. Then no cap of [`PostingCaps::POSTS`] is reached, the site-wide ones first, then
/// the Member's, whose first day starts when they consented. Last, the Tags that do not exist yet
/// fit the [`NewTagCap`]: reusing one is free, and a form whose new Tags do not all fit creates
/// none.
///
/// The **Problem** that fills a site-wide cap is stored, and the **Operator** is emailed; a
/// failed email changes nothing, since the Problem is posted whether or not they hear of it.
///
/// # Errors
///
/// [`PostProblemError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn post_problem<M: MemberRepository, P: ProblemRepository, O: OperatorEmailSender>(
    members: &M,
    problems: &P,
    operator: &O,
    request: PostingRequest<'_>,
    now: OffsetDateTime,
) -> Result<ProblemPosted, PostProblemError> {
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(PostProblemError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(PostProblemError::Blocked);
    }
    let problem = Problem::new(
        request.id,
        request.title,
        request.description,
        request.place,
        now,
    )?;
    let known = problems.category_slugs().await?;
    let categories = CategoryChoice::new(request.categories, &known)?;
    let tags = judged_tags(problems, request.tags).await??;
    let posted = |number| PostedProblem {
        number,
        title: problem.title().to_owned(),
    };
    let caps = PostingCaps::POSTS.in_force(member.consented_at(), now);
    match problems
        .post(
            &problem,
            &categories,
            &tags,
            member.id(),
            &caps,
            &NewTagCap::at(now),
        )
        .await?
    {
        Posting::Posted {
            number,
            fills_site_cap: None,
        } => Ok(ProblemPosted::Stored(posted(number))),
        Posting::Posted {
            number,
            fills_site_cap: Some(cap),
        } => {
            let email = OperatorEmail::PostingCapFilled {
                kind: PostKind::Problem,
                number,
                cap,
            };
            // A failed email fails nothing: the sender logged why, and the Problem stands.
            let _ = operator.tell_operator(&email).await;
            Ok(ProblemPosted::StoredFillingSiteCap(posted(number), cap))
        }
        Posting::AlreadyPosted(earlier) if now - earlier.posted_at < REPEAT_WINDOW => {
            Ok(ProblemPosted::Repeat(posted(earlier.number)))
        }
        Posting::AlreadyPosted(earlier) => Err(PostProblemError::Duplicate(earlier.number)),
        Posting::CapReached(reached) => Err(PostProblemError::CapReached(reached)),
        Posting::TagCapReached(reached) => Err(PostProblemError::TagCapReached(reached)),
        Posting::NoMember => Err(PostProblemError::NoMember),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryProblems, Post};
    use super::super::hide_problem::hide_problem;
    use super::super::remove_problem::remove_problem;
    use super::*;
    use crate::images::application::fakes::InMemoryStore;
    use crate::members::application::fakes::InMemoryOperator;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::members::{Block, MemberId};
    use crate::problems::{CategoryError, Hiding, Remover, TagError, Wait};
    use crate::reports::ReportReason;

    /// The version of the **Privacy notice** the fake Members consented to.
    const IN_FORCE: u32 = 1;
    const TITLE: &str = "No pharmacy opens at night in Guamani";
    const DESCRIPTION: &str = "The nearest one is an hour away.";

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

    fn blocked_ana() -> InMemoryMembers {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        site().with_block(&address("ana"), block)
    }

    fn id(seed: u128) -> Uuid {
        Uuid::from_u128(seed)
    }

    /// `member` posting [`TITLE`] and [`DESCRIPTION`] with no **Place**, under the id `seed`.
    fn request(member: &Member, seed: u128) -> PostingRequest<'_> {
        PostingRequest {
            member,
            consent_version: IN_FORCE,
            id: id(seed),
            title: TITLE,
            description: DESCRIPTION,
            place: None,
            categories: &["salud"],
            tags: "",
        }
    }

    fn post(
        members: &InMemoryMembers,
        problems: &InMemoryProblems,
        request: PostingRequest<'_>,
        now: OffsetDateTime,
    ) -> Result<ProblemPosted, PostProblemError> {
        let operator = InMemoryOperator::default();
        post_telling(members, problems, &operator, request, now)
    }

    fn post_telling(
        members: &InMemoryMembers,
        problems: &InMemoryProblems,
        operator: &InMemoryOperator,
        request: PostingRequest<'_>,
        now: OffsetDateTime,
    ) -> Result<ProblemPosted, PostProblemError> {
        block_on(post_problem(members, problems, operator, request, now))
    }

    fn stored(number: i64, title: &str) -> ProblemPosted {
        ProblemPosted::Stored(PostedProblem {
            number,
            title: title.to_owned(),
        })
    }

    fn repeat_of(number: i64) -> ProblemPosted {
        ProblemPosted::Repeat(PostedProblem {
            number,
            title: TITLE.to_owned(),
        })
    }

    /// Ana's first post, at `posted_at`, which takes the number 1.
    fn ana_posted_at(posted_at: OffsetDateTime) -> InMemoryProblems {
        let problems = InMemoryProblems::default();
        post(&site(), &problems, request(&ana(), 1), posted_at).unwrap();
        problems
    }

    #[test]
    fn a_member_posts_a_problem_stored_cleaned_with_its_place_and_who_posted_it() {
        let ana = ana();
        let problems = InMemoryProblems::default();
        let typed = PostingRequest {
            title: "  No pharmacy opens\tat night  ",
            description: "The nearest one\r\n\r\n\r\nis an hour away.  ",
            place: Some("  Guamaní,   Quito "),
            ..request(&ana, 7)
        };

        let posted = post(&site(), &problems, typed, NOW);

        assert_eq!(posted, Ok(stored(1, "No pharmacy opens at night")));
        let expected = Problem::new(
            id(7),
            "No pharmacy opens at night",
            "The nearest one\n\nis an hour away.",
            Some("Guamaní, Quito"),
            NOW,
        )
        .unwrap();
        assert_eq!(
            problems.posts(),
            [Post {
                number: 1,
                problem: expected,
                categories: vec!["salud".to_owned()],
                tags: Vec::new(),
                posted_by: ana.id(),
            }]
        );
    }

    #[test]
    fn a_member_whose_consent_is_to_an_older_privacy_notice_is_refused_before_anything_else() {
        let ana = ana();
        let problems = InMemoryProblems::default();
        let typed = PostingRequest {
            consent_version: IN_FORCE + 1,
            title: "",
            ..request(&ana, 1)
        };

        let posted = post(&blocked_ana(), &problems, typed, NOW);

        assert_eq!(posted, Err(PostProblemError::ConsentNotCurrent));
        assert_eq!(problems.posts(), []);
    }

    #[test]
    fn a_blocked_member_is_refused_before_what_they_typed_is_checked() {
        let ana = ana();
        let problems = InMemoryProblems::default();
        let typed = PostingRequest {
            title: "",
            ..request(&ana, 1)
        };

        let posted = post(&blocked_ana(), &problems, typed, NOW);

        assert_eq!(posted, Err(PostProblemError::Blocked));
        assert_eq!(problems.posts(), []);
    }

    #[test]
    fn a_blocked_member_is_refused_even_the_repeat_of_a_problem_they_posted() {
        let ana = ana();
        let problems = ana_posted_at(NOW);

        let again = post(&blocked_ana(), &problems, request(&ana, 2), NOW);

        assert_eq!(again, Err(PostProblemError::Blocked));
        assert_eq!(problems.posts().len(), 1);
    }

    #[test]
    fn a_member_whose_block_lapsed_may_post() {
        let ana = ana();
        let block = Block::new(ReportReason::Other, None, NOW).unwrap();
        let members = site().with_block(&address("ana"), block);
        let problems = InMemoryProblems::default();

        let posted = post(&members, &problems, request(&ana, 1), block.until());

        assert_eq!(posted, Ok(stored(1, TITLE)));
    }

    #[test]
    fn each_broken_rule_of_the_entity_is_refused_with_its_error() {
        let ana = ana();
        let long = "a".repeat(121);
        let cases = [
            (" ", DESCRIPTION, None, ProblemError::BlankTitle),
            (long.as_str(), DESCRIPTION, None, ProblemError::TitleTooLong),
            (TITLE, "\n \n", None, ProblemError::BlankDescription),
            (
                TITLE,
                &"a".repeat(5_001),
                None,
                ProblemError::DescriptionTooLong,
            ),
            (
                TITLE,
                DESCRIPTION,
                Some(&long[..81]),
                ProblemError::PlaceTooLong,
            ),
        ];
        for (title, description, place, error) in cases {
            let problems = InMemoryProblems::default();
            let typed = PostingRequest {
                title,
                description,
                place,
                ..request(&ana, 1)
            };

            let posted = post(&site(), &problems, typed, NOW);

            assert_eq!(posted, Err(PostProblemError::Refused(error)));
            assert_eq!(problems.posts(), []);
        }
    }

    #[test]
    fn a_broken_rule_is_refused_before_a_duplicate_is_looked_for() {
        let ana = ana();
        let problems = ana_posted_at(NOW - Duration::days(1));
        let typed = PostingRequest {
            place: Some(&"a".repeat(81)),
            ..request(&ana, 2)
        };

        let posted = post(&site(), &problems, typed, NOW);

        assert_eq!(
            posted,
            Err(PostProblemError::Refused(ProblemError::PlaceTooLong))
        );
    }

    #[test]
    fn a_problem_is_filed_under_its_categories_in_the_lists_order_and_carries_its_tags() {
        let ana = ana();
        let problems = InMemoryProblems::default();
        let typed = PostingRequest {
            categories: &["educacion", "movilidad", "salud"],
            tags: " Ciclovía, la   floresta,, ciclovia ,",
            ..request(&ana, 1)
        };

        let posted = post(&site(), &problems, typed, NOW);

        assert_eq!(posted, Ok(stored(1, TITLE)));
        let stored = &problems.posts()[0];
        assert_eq!(stored.categories, ["movilidad", "salud", "educacion"]);
        assert_eq!(stored.tags, ["ciclovía", "la floresta"]);
    }

    #[test]
    fn a_problem_with_one_category_and_no_tags_is_posted() {
        let ana = ana();
        let problems = InMemoryProblems::default();
        let typed = PostingRequest {
            categories: &["otro"],
            tags: " , ",
            ..request(&ana, 1)
        };

        let posted = post(&site(), &problems, typed, NOW);

        assert_eq!(posted, Ok(stored(1, TITLE)));
        assert_eq!(problems.posts()[0].categories, ["otro"]);
        assert_eq!(problems.posts()[0].tags, Vec::<String>::new());
    }

    #[test]
    fn each_broken_rule_of_the_categories_is_refused_with_its_error_and_stores_nothing() {
        let ana = ana();
        let cases: [(&[&str], CategoryError); 5] = [
            (&[], CategoryError::NoneChosen),
            (&["inventada"], CategoryError::NoneChosen),
            (
                &["movilidad", "seguridad", "basura", "salud"],
                CategoryError::TooMany,
            ),
            (&["otro", "salud"], CategoryError::OtherWithAnother),
            (
                &["otro", "salud", "inventada"],
                CategoryError::OtherWithAnother,
            ),
        ];
        for (categories, error) in cases {
            let problems = InMemoryProblems::default();
            let typed = PostingRequest {
                categories,
                ..request(&ana, 1)
            };

            let posted = post(&site(), &problems, typed, NOW);

            assert_eq!(
                posted,
                Err(PostProblemError::Categories(error)),
                "{categories:?}"
            );
            assert_eq!(problems.posts(), []);
        }
    }

    #[test]
    fn a_tag_out_of_shape_is_refused_naming_the_first_and_stores_nothing() {
        let ana = ana();
        let problems = InMemoryProblems::default();
        let typed = PostingRequest {
            tags: "buses, #Quito, x",
            ..request(&ana, 1)
        };

        let posted = post(&site(), &problems, typed, NOW);

        assert_eq!(
            posted,
            Err(PostProblemError::Tags(TagError::OutOfShape {
                tag: "#Quito".to_owned()
            }))
        );
        assert_eq!(problems.posts(), []);
    }

    #[test]
    fn seven_tags_are_refused_and_six_with_a_repeat_pass() {
        let ana = ana();
        let seven = PostingRequest {
            tags: "uno, dos, tres, cuatro, cinco, seis, siete",
            ..request(&ana, 1)
        };
        let six_and_a_repeat = PostingRequest {
            tags: "uno, dos, tres, cuatro, cinco, seis, UNO",
            ..request(&ana, 1)
        };

        let refused_problems = InMemoryProblems::default();
        let refused = post(&site(), &refused_problems, seven, NOW);
        let passed_problems = InMemoryProblems::default();
        let passed = post(&site(), &passed_problems, six_and_a_repeat, NOW);

        assert_eq!(refused, Err(PostProblemError::Tags(TagError::TooMany)));
        assert_eq!(refused_problems.posts(), []);
        assert_eq!(passed, Ok(stored(1, TITLE)));
        assert_eq!(passed_problems.posts()[0].tags.len(), 6);
    }

    #[test]
    fn the_place_is_judged_before_the_categories_and_the_categories_before_the_tags() {
        let ana = ana();
        let long_place = "a".repeat(81);
        let bad_place = PostingRequest {
            place: Some(&long_place),
            categories: &[],
            tags: "#",
            ..request(&ana, 1)
        };
        let no_category = PostingRequest {
            categories: &[],
            tags: "#",
            ..request(&ana, 1)
        };

        let place_first = post(&site(), &InMemoryProblems::default(), bad_place, NOW);
        let categories_next = post(&site(), &InMemoryProblems::default(), no_category, NOW);

        assert_eq!(
            place_first,
            Err(PostProblemError::Refused(ProblemError::PlaceTooLong))
        );
        assert_eq!(
            categories_next,
            Err(PostProblemError::Categories(CategoryError::NoneChosen))
        );
    }

    #[test]
    fn the_categories_and_tags_are_judged_before_a_duplicate_is_looked_for() {
        let ana = ana();
        let problems = ana_posted_at(NOW - Duration::days(1));
        let typed = PostingRequest {
            tags: "uno, dos, tres, cuatro, cinco, seis, siete",
            ..request(&ana, 2)
        };

        let posted = post(&site(), &problems, typed, NOW);

        assert_eq!(posted, Err(PostProblemError::Tags(TagError::TooMany)));
    }

    #[test]
    fn the_same_problem_posted_again_within_ten_minutes_leads_to_the_first_and_stores_nothing() {
        let ana = ana();
        let problems = ana_posted_at(NOW);
        let last_moment = NOW + REPEAT_WINDOW - Duration::SECOND;

        let again = post(&site(), &problems, request(&ana, 2), last_moment);

        assert_eq!(again, Ok(repeat_of(1)));
        assert_eq!(problems.posts().len(), 1);
    }

    #[test]
    fn the_same_problem_posted_again_ten_minutes_later_is_refused_as_a_duplicate_with_its_number() {
        let ana = ana();
        let problems = ana_posted_at(NOW);

        let again = post(&site(), &problems, request(&ana, 2), NOW + REPEAT_WINDOW);

        assert_eq!(again, Err(PostProblemError::Duplicate(1)));
        assert_eq!(problems.posts().len(), 1);
    }

    #[test]
    fn a_duplicate_is_compared_as_stored_so_text_that_cleans_to_the_same_is_the_same() {
        let ana = ana();
        let problems = ana_posted_at(NOW);
        let typed = PostingRequest {
            title: &format!("  {TITLE}  "),
            description: &format!("{DESCRIPTION}\r\n\r\n"),
            ..request(&ana, 2)
        };

        let again = post(&site(), &problems, typed, NOW);

        assert_eq!(again, Ok(repeat_of(1)));
    }

    #[test]
    fn the_place_is_not_compared_for_a_duplicate() {
        let ana = ana();
        let problems = ana_posted_at(NOW - Duration::days(1));
        let typed = PostingRequest {
            place: Some("Quito"),
            ..request(&ana, 2)
        };

        let again = post(&site(), &problems, typed, NOW);

        assert_eq!(again, Err(PostProblemError::Duplicate(1)));
    }

    #[test]
    fn a_hidden_problem_still_counts_as_a_duplicate() {
        let ana = ana();
        let problems = ana_posted_at(NOW - Duration::days(1));
        let hiding = Hiding::new(ReportReason::SpamOrAdvertising, "", NOW);
        block_on(hide_problem(&problems, 1, &hiding)).unwrap();

        let again = post(&site(), &problems, request(&ana, 2), NOW);

        assert_eq!(again, Err(PostProblemError::Duplicate(1)));
    }

    #[test]
    fn a_problem_with_another_title_or_description_is_no_duplicate() {
        let ana = ana();
        let problems = ana_posted_at(NOW);
        let retitled = PostingRequest {
            title: "No pharmacy opens on Sundays",
            ..request(&ana, 2)
        };
        let redescribed = PostingRequest {
            description: "The nearest one is two hours away.",
            ..request(&ana, 3)
        };

        // A day apart, after Ana's first day, so that no cap refuses them.
        assert_eq!(
            post(&site(), &problems, retitled, NOW + Duration::days(1)),
            Ok(stored(2, "No pharmacy opens on Sundays"))
        );
        assert_eq!(
            post(&site(), &problems, redescribed, NOW + Duration::days(2)),
            Ok(stored(3, TITLE))
        );
    }

    #[test]
    fn the_same_problem_posted_by_another_member_is_no_duplicate() {
        let beto = beto();
        let problems = ana_posted_at(NOW);

        let posted = post(&site(), &problems, request(&beto, 2), NOW);

        assert_eq!(posted, Ok(stored(2, TITLE)));
        assert_eq!(problems.posts()[1].posted_by, beto.id());
    }

    /// `member` posting a **Problem** of their own, titled `title`, under the id `seed`.
    fn another<'a>(member: &'a Member, seed: u128, title: &'a str) -> PostingRequest<'a> {
        PostingRequest {
            title,
            ..request(member, seed)
        }
    }

    #[test]
    fn a_second_problem_within_a_minute_is_refused_with_the_wait_and_stores_nothing() {
        let ana = ana();
        let problems = ana_posted_at(NOW);

        let second = post(
            &site(),
            &problems,
            another(&ana, 2, "No bus after ten"),
            NOW + Duration::seconds(30),
        );

        assert_eq!(
            second,
            Err(PostProblemError::CapReached(CapReached::PerMinute(
                Wait::Minutes(1)
            )))
        );
        assert_eq!(problems.posts().len(), 1);
    }

    #[test]
    fn a_third_problem_on_the_first_day_after_consenting_is_refused() {
        let ana = ana();
        let problems = ana_posted_at(NOW);
        let second = another(&ana, 2, "No bus after ten");
        post(&site(), &problems, second, NOW + Duration::hours(1)).unwrap();

        let third = post(
            &site(),
            &problems,
            another(&ana, 3, "No clinic on Saturdays"),
            NOW + Duration::hours(2),
        );

        assert_eq!(
            third,
            Err(PostProblemError::CapReached(CapReached::FirstDay(
                Wait::Hours(22)
            )))
        );
        assert_eq!(problems.posts().len(), 2);
    }

    #[test]
    fn a_hidden_problem_still_counts_toward_its_posters_caps() {
        let ana = ana();
        let problems = ana_posted_at(NOW);
        let hiding = Hiding::new(ReportReason::SpamOrAdvertising, "", NOW);
        block_on(hide_problem(&problems, 1, &hiding)).unwrap();

        let second = post(
            &site(),
            &problems,
            another(&ana, 2, "No bus after ten"),
            NOW + Duration::seconds(30),
        );

        assert!(
            matches!(second, Err(PostProblemError::CapReached(_))),
            "{second:?}"
        );
    }

    /// Removes the **Problem** numbered 1 as `remover`, at `now`.
    fn remove_the_first(problems: &InMemoryProblems, remover: Remover, now: OffsetDateTime) {
        block_on(remove_problem(
            problems,
            &InMemoryStore::default(),
            1,
            remover,
            now,
        ))
        .unwrap();
    }

    #[test]
    fn a_removed_problem_still_counts_toward_its_posters_caps() {
        let ana = ana();
        let problems = ana_posted_at(NOW);
        remove_the_first(&problems, Remover::Poster(ana.id()), NOW);

        let second = post(
            &site(),
            &problems,
            another(&ana, 2, "No bus after ten"),
            NOW + Duration::seconds(30),
        );

        assert_eq!(
            second,
            Err(PostProblemError::CapReached(CapReached::PerMinute(
                Wait::Minutes(1)
            )))
        );
        assert!(problems.posts().is_empty());
    }

    #[test]
    fn a_problem_a_maintainer_removed_still_counts_toward_its_posters_caps() {
        let ana = ana();
        let problems = ana_posted_at(NOW);
        let second = another(&ana, 2, "No bus after ten");
        post(&site(), &problems, second, NOW + Duration::hours(1)).unwrap();
        let maintainer = Remover::Maintainer(ReportReason::SpamOrAdvertising);
        remove_the_first(&problems, maintainer, NOW + Duration::hours(1));

        let third = post(
            &site(),
            &problems,
            another(&ana, 3, "No clinic on Saturdays"),
            NOW + Duration::hours(2),
        );

        assert_eq!(
            third,
            Err(PostProblemError::CapReached(CapReached::FirstDay(
                Wait::Hours(22)
            )))
        );
    }

    #[test]
    fn a_removed_problem_is_no_duplicate_and_the_same_text_is_posted_again() {
        let ana = ana();
        let problems = ana_posted_at(NOW);
        remove_the_first(&problems, Remover::Poster(ana.id()), NOW);

        let again = post(
            &site(),
            &problems,
            request(&ana, 2),
            NOW + Duration::hours(1),
        );

        assert_eq!(again, Ok(stored(2, TITLE)));
    }

    #[test]
    fn the_same_problem_again_within_the_minute_is_a_repeat_not_a_cap() {
        let ana = ana();
        let problems = ana_posted_at(NOW);

        let again = post(
            &site(),
            &problems,
            request(&ana, 2),
            NOW + Duration::seconds(30),
        );

        assert_eq!(again, Ok(repeat_of(1)));
    }

    #[test]
    fn an_older_duplicate_is_refused_as_one_even_when_a_cap_is_reached() {
        let ana = ana();
        let problems = ana_posted_at(NOW);
        let second = another(&ana, 2, "No bus after ten");
        post(&site(), &problems, second, NOW + Duration::minutes(20)).unwrap();

        let again = post(
            &site(),
            &problems,
            request(&ana, 3),
            NOW + Duration::minutes(20),
        );

        assert_eq!(again, Err(PostProblemError::Duplicate(1)));
    }

    #[test]
    fn a_broken_rule_is_refused_before_the_caps_are_counted() {
        let ana = ana();
        let problems = ana_posted_at(NOW);

        let blank = post(
            &site(),
            &problems,
            another(&ana, 2, " "),
            NOW + Duration::seconds(30),
        );

        assert_eq!(
            blank,
            Err(PostProblemError::Refused(ProblemError::BlankTitle))
        );
    }

    /// Problems with 59 **Problems** posted within the last hour by 59 other **Members**.
    fn fifty_nine_posted_across_the_site() -> InMemoryProblems {
        let problems = InMemoryProblems::default();
        for seed in 0..59 {
            let neighbour = member(100 + seed, "vecino");
            let posted_at =
                NOW - Duration::minutes(59) + Duration::seconds(seed.try_into().unwrap());
            post(
                &site(),
                &problems,
                request(&neighbour, 100 + seed),
                posted_at,
            )
            .unwrap();
        }
        problems
    }

    #[test]
    fn the_problem_that_fills_a_site_wide_cap_is_stored_and_the_operator_is_told_once() {
        let ana = ana();
        let beto = beto();
        let problems = fifty_nine_posted_across_the_site();
        let operator = InMemoryOperator::default();

        let sixtieth = post_telling(&site(), &problems, &operator, request(&ana, 1), NOW);
        let sixty_first = post_telling(&site(), &problems, &operator, request(&beto, 2), NOW);

        let Ok(ProblemPosted::StoredFillingSiteCap(posted, cap)) = sixtieth else {
            panic!("the sixtieth was not stored filling the cap: {sixtieth:?}");
        };
        assert_eq!((cap.limit(), cap.window()), (60, Duration::hours(1)));
        assert_eq!(
            operator.told(),
            [OperatorEmail::PostingCapFilled {
                kind: PostKind::Problem,
                number: posted.number,
                cap,
            }]
        );
        assert_eq!(
            sixty_first,
            Err(PostProblemError::CapReached(CapReached::SiteWide(
                Wait::Minutes(1)
            )))
        );
        assert_eq!(problems.posts().len(), 60);
    }

    #[test]
    fn a_failed_email_to_the_operator_leaves_the_problem_posted() {
        let ana = ana();
        let problems = fifty_nine_posted_across_the_site();
        let operator = InMemoryOperator::default();
        operator.fail();

        let sixtieth = post_telling(&site(), &problems, &operator, request(&ana, 1), NOW);

        assert!(
            matches!(sixtieth, Ok(ProblemPosted::StoredFillingSiteCap(..))),
            "{sixtieth:?}"
        );
        assert_eq!(problems.posts().len(), 60);
    }

    #[test]
    fn a_problem_that_fills_no_cap_tells_the_operator_nothing() {
        let ana = ana();
        let problems = InMemoryProblems::default();
        let operator = InMemoryOperator::default();

        post_telling(&site(), &problems, &operator, request(&ana, 1), NOW).unwrap();

        assert_eq!(operator.told(), []);
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_posts_nothing() {
        let ana = ana();
        let problems = InMemoryProblems::default().without_member(ana.id());

        let posted = post(&site(), &problems, request(&ana, 1), NOW);

        assert_eq!(posted, Err(PostProblemError::NoMember));
        assert_eq!(problems.posts(), []);
    }

    /// Problems where `member_id` created `count` new **Tags**, one a minute, the latest an
    /// hour before [`NOW`].
    fn tags_created_by(member_id: MemberId, count: i64) -> InMemoryProblems {
        (0..count).fold(InMemoryProblems::default(), |problems, n| {
            let at = NOW - Duration::hours(1) - Duration::minutes(n);
            problems.with_tag_created(member_id, at)
        })
    }

    fn tagged<'a>(member: &'a Member, tags: &'a str) -> PostingRequest<'a> {
        PostingRequest {
            tags,
            ..request(member, 1)
        }
    }

    #[test]
    fn each_new_tag_is_logged_with_the_member_and_the_time_and_a_reused_one_is_not() {
        let ana = ana();
        let problems = InMemoryProblems::default().with_tag("agua");

        post(&site(), &problems, tagged(&ana, "Agua, bache, Peñón"), NOW).unwrap();

        assert_eq!(problems.tags(), ["agua", "bache", "penon"]);
        assert_eq!(problems.tag_creations(), [(ana.id(), NOW), (ana.id(), NOW)]);
    }

    #[test]
    fn the_twentieth_new_tag_of_a_day_is_created() {
        let ana = ana();
        let problems = tags_created_by(ana.id(), 19);

        let posted = post(&site(), &problems, tagged(&ana, "bache"), NOW);

        assert_eq!(posted, Ok(stored(1, TITLE)));
        assert_eq!(problems.tag_creations().len(), 20);
    }

    #[test]
    fn the_twenty_first_new_tag_of_a_day_is_refused_with_the_hours_to_wait_and_stores_nothing() {
        let ana = ana();
        let problems = tags_created_by(ana.id(), 20);

        let posted = post(&site(), &problems, tagged(&ana, "bache"), NOW);

        // The oldest was created an hour and 19 minutes ago: it leaves the day in 22 hours 41.
        let Err(PostProblemError::TagCapReached(reached)) = posted else {
            panic!("{posted:?}");
        };
        assert_eq!(reached.hours(), 23);
        assert_eq!(problems.posts(), []);
        assert!(problems.tags().is_empty());
        assert_eq!(problems.tag_creations().len(), 20);
    }

    #[test]
    fn a_form_that_would_cross_the_cap_creates_no_tag() {
        let ana = ana();
        let problems = tags_created_by(ana.id(), 18);

        let posted = post(&site(), &problems, tagged(&ana, "agua, bache, luz"), NOW);

        assert!(
            matches!(posted, Err(PostProblemError::TagCapReached(_))),
            "{posted:?}"
        );
        assert_eq!(problems.posts(), []);
        assert!(problems.tags().is_empty());
        assert_eq!(problems.tag_creations().len(), 18);
    }

    #[test]
    fn a_member_at_the_cap_still_posts_with_tags_that_exist_in_any_spelling() {
        let ana = ana();
        let problems = tags_created_by(ana.id(), 20)
            .with_tag("agua")
            .with_tag("penon");

        let posted = post(&site(), &problems, tagged(&ana, "AGUA, peñón"), NOW);

        assert_eq!(posted, Ok(stored(1, TITLE)));
        assert_eq!(problems.tag_creations().len(), 20);
    }

    #[test]
    fn a_refused_tag_in_any_spelling_refuses_the_form_naming_the_first_and_stores_nothing() {
        let ana = ana();
        let problems = InMemoryProblems::default()
            .with_refused_tag("pelado")
            .with_refused_tag("feo");

        let posted = post(&site(), &problems, tagged(&ana, "agua, PELADO, feo"), NOW);

        assert_eq!(
            posted,
            Err(PostProblemError::Tags(TagError::Unavailable {
                tag: "pelado".to_owned()
            }))
        );
        assert_eq!(problems.posts(), []);
        assert!(problems.tags().is_empty());
        assert!(problems.tag_creations().is_empty());
    }

    #[test]
    fn a_tag_out_of_shape_is_told_before_a_refused_one() {
        let ana = ana();
        let problems = InMemoryProblems::default().with_refused_tag("pelado");

        let posted = post(&site(), &problems, tagged(&ana, "pelado, #agua"), NOW);

        assert_eq!(
            posted,
            Err(PostProblemError::Tags(TagError::OutOfShape {
                tag: "#agua".to_owned()
            }))
        );
    }

    #[test]
    fn a_merged_tag_is_stored_as_its_target_and_may_make_a_repeat() {
        let ana = ana();
        let problems = InMemoryProblems::default().with_merged_tag("basuras", "basura");

        post(
            &site(),
            &problems,
            tagged(&ana, "Basuras, agua, basura"),
            NOW,
        )
        .unwrap();

        assert_eq!(problems.posts()[0].tags, ["basura", "agua"]);
        assert_eq!(problems.tags(), ["agua", "basura"]);
    }

    #[test]
    fn a_merged_tag_creates_no_tag_and_counts_nothing_toward_the_cap() {
        let ana = ana();
        let problems = tags_created_by(ana.id(), 20)
            .with_merged_tag("basuras", "basura")
            .with_tag("basura");

        let posted = post(&site(), &problems, tagged(&ana, "basuras"), NOW);

        assert_eq!(posted, Ok(stored(1, TITLE)));
        assert_eq!(problems.tags(), ["basura"]);
        assert_eq!(problems.tag_creations().len(), 20);
    }

    #[test]
    fn a_merged_tag_whose_target_has_no_row_is_free_of_the_cap_and_logs_no_creation() {
        let ana = ana();
        // As `tag merge` of a word no Problem carries leaves it: the target has no row.
        let problems = tags_created_by(ana.id(), 20).with_merged_tag("basuras", "basura");

        let posted = post(&site(), &problems, tagged(&ana, "Basuras"), NOW);

        assert_eq!(posted, Ok(stored(1, TITLE)));
        assert_eq!(problems.posts()[0].tags, ["basura"]);
        assert_eq!(problems.tags(), ["basura"]);
        assert_eq!(problems.tag_creations().len(), 20);
    }

    #[test]
    fn a_merged_tag_whose_target_has_no_row_logs_no_creation_under_the_cap() {
        let ana = ana();
        let problems = InMemoryProblems::default().with_merged_tag("basuras", "basura");

        post(&site(), &problems, tagged(&ana, "basuras, agua"), NOW).unwrap();

        assert_eq!(problems.tags(), ["agua", "basura"]);
        assert_eq!(problems.tag_creations(), [(ana.id(), NOW)]);
    }

    #[test]
    fn a_target_without_a_row_typed_as_it_is_still_counts_toward_the_cap() {
        let ana = ana();
        let problems = tags_created_by(ana.id(), 20).with_merged_tag("basuras", "basura");

        let posted = post(&site(), &problems, tagged(&ana, "basura"), NOW);

        assert!(matches!(posted, Err(PostProblemError::TagCapReached(_))));
        assert_eq!(problems.posts(), []);
        assert!(problems.tags().is_empty());
    }

    #[test]
    fn six_after_merging_pass_and_seven_do_not() {
        let ana = ana();
        let seven_making_six = tagged(&ana, "uno, dos, tres, cuatro, cinco, seis, basuras");
        let seven = tagged(&ana, "uno, dos, tres, cuatro, cinco, seis, basura, siete");
        let merged = || InMemoryProblems::default().with_merged_tag("basuras", "uno");

        let passed_problems = merged();
        let passed = post(&site(), &passed_problems, seven_making_six, NOW);
        let refused_problems = merged();
        let refused = post(&site(), &refused_problems, seven, NOW);

        assert_eq!(passed, Ok(stored(1, TITLE)));
        assert_eq!(passed_problems.posts()[0].tags.len(), 6);
        assert_eq!(refused, Err(PostProblemError::Tags(TagError::TooMany)));
        assert_eq!(refused_problems.posts(), []);
    }

    #[test]
    fn a_tag_merged_into_one_since_refused_refuses_the_form_naming_what_was_typed() {
        let ana = ana();
        let problems = InMemoryProblems::default()
            .with_merged_tag("basuras", "basura")
            .with_refused_tag("basura");

        let posted = post(&site(), &problems, tagged(&ana, "Basuras"), NOW);

        assert_eq!(
            posted,
            Err(PostProblemError::Tags(TagError::Unavailable {
                tag: "basuras".to_owned()
            }))
        );
    }

    #[test]
    fn another_members_new_tags_do_not_count_toward_the_cap() {
        let ana = ana();
        let problems = tags_created_by(beto().id(), 20);

        let posted = post(&site(), &problems, tagged(&ana, "bache"), NOW);

        assert_eq!(posted, Ok(stored(1, TITLE)));
    }

    #[test]
    fn a_new_tag_of_a_removed_problem_still_counts_toward_the_day() {
        let ana = ana();
        let problems = tags_created_by(ana.id(), 19);
        post(&site(), &problems, tagged(&ana, "bache"), NOW).unwrap();
        remove_the_first(&problems, Remover::Poster(ana.id()), NOW);
        assert!(problems.tags().is_empty());

        let again = PostingRequest {
            tags: "luz",
            ..another(&ana, 2, "No bus after ten")
        };
        let posted = post(&site(), &problems, again, NOW + Duration::hours(1));

        assert!(
            matches!(posted, Err(PostProblemError::TagCapReached(_))),
            "{posted:?}"
        );
    }

    #[test]
    fn the_cap_on_new_tags_is_judged_after_the_duplicate_check_and_the_posting_caps() {
        let ana = ana();
        let problems = tags_created_by(ana.id(), 20);
        post(&site(), &problems, request(&ana, 1), NOW).unwrap();
        let later = NOW + Duration::hours(1);

        let duplicate = post(&site(), &problems, tagged(&ana, "bache"), later);
        let too_soon = PostingRequest {
            tags: "bache",
            ..another(&ana, 2, "No bus after ten")
        };
        let capped = post(&site(), &problems, too_soon, NOW + Duration::seconds(30));

        assert_eq!(duplicate, Err(PostProblemError::Duplicate(1)));
        assert!(
            matches!(capped, Err(PostProblemError::CapReached(_))),
            "{capped:?}"
        );
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let problems = InMemoryProblems::default();
        problems.fail();

        let posted = post(&site(), &problems, request(&ana, 1), NOW);

        assert_eq!(posted, Err(PostProblemError::Repository(RepositoryError)));
    }

    #[test]
    fn a_member_repository_that_fails_is_an_error_and_stores_nothing() {
        let ana = ana();
        let members = site();
        members.fail();
        let problems = InMemoryProblems::default();

        let posted = post(&members, &problems, request(&ana, 1), NOW);

        assert_eq!(posted, Err(PostProblemError::Repository(RepositoryError)));
        assert_eq!(problems.posts(), []);
    }
}
