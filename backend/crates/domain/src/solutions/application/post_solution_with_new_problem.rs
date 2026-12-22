use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{
    NamedSolution, NewSolution, PostingWithNewProblem, PublicRepository, RepositoryCheckRepository,
    SolutionRepository,
};
use super::post_solution::{
    NothingToPost, PostSolutionRequest, SolutionRefusal, already, check_of, is_repeat,
    new_repository, still_usable, tell_of_a_filled_cap,
};
use super::solution_form::judged_form;
use crate::members::MemberId;
use crate::members::application::{
    MemberRepository, OperatorEmailSender, RepositoryError, may_write,
};
use crate::problems::application::{PostedProblem, TagRepository};
use crate::problems::{
    CapReached, CapsInForce, NewTagCap, PostKind, PostingCap, PostingCaps, Problem, ProblemError,
};

/// A new **Problem** as a **Member** typed it in the form of a **Solution**. How it is filed is
/// not here: it takes the **Categories** and the **Tags** chosen for the **Solution**.
#[derive(Debug, Clone, Copy)]
pub struct TypedProblem<'a> {
    /// The id it takes, issued by the caller.
    pub id: Uuid,
    /// The title, as typed.
    pub title: &'a str,
    /// The description, as typed.
    pub description: &'a str,
    /// The **Place**, as typed, if the form had one.
    pub place: Option<&'a str>,
}

/// A **Member** posting a **Solution** with the new **Problem** it addresses.
#[derive(Debug, Clone, Copy)]
pub struct PostWithNewProblemRequest<'a> {
    /// The **Solution**, as posting one for a **Problem** on the site takes it. A `number` in it
    /// is a second **Problem**, which is refused: a **Solution** is posted for exactly one.
    pub solution: PostSolutionRequest<'a>,
    /// The **Problem**.
    pub problem: TypedProblem<'a>,
}

/// What became of a post that was not refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostedWithNewProblem {
    /// Both were stored, and that the **Solution** addresses the **Problem**.
    Stored {
        /// The **Solution**, by the number it took.
        solution: NamedSolution,
        /// The site-wide cap on **Solutions** it filled, if it filled one: posting them is closed
        /// for everyone until the window rolls over, and the **Operator** was told.
        fills_solution_cap: Option<PostingCap>,
        /// The **Problem**, by the number it took.
        problem: PostedProblem,
        /// The same for **Problems**.
        fills_problem_cap: Option<PostingCap>,
    },
    /// The **Member** posted the same **Repository** with the same **Problem** within the
    /// [`REPEAT_WINDOW`](crate::problems::REPEAT_WINDOW); nothing was stored, and this is the
    /// **Solution** the first post stored.
    Repeat(NamedSolution),
}

/// Why the new **Problem** may not be posted, and so the **Solution** neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NewProblemRefusal {
    /// The form named a **Problem** already on the site too.
    #[error("a Problem on the site was chosen too")]
    AnotherChosen,
    /// What was typed breaks a rule of the **Problem** entity.
    #[error(transparent)]
    Text(#[from] ProblemError),
    /// The **Member** already posted the same **Problem**, which has this number: the one the
    /// **Solution** may address in its place, unless it is **Hidden**.
    #[error("the Member already posted this Problem")]
    Duplicate(i64),
    /// A cap on posting **Problems**, of the whole site or of the **Member**, is reached
    /// (ADR 0019).
    #[error("a cap on posting Problems is reached")]
    CapReached(CapReached),
}

/// Why neither was posted. Nothing was stored.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PostWithNewProblemError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept
    /// again first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// The **Solution** may not be posted, whatever the **Problem**.
    #[error("the Solution may not be posted")]
    Solution(#[source] SolutionRefusal),
    /// The **Problem** may not be posted, though the **Solution** may be for another.
    #[error("the new Problem may not be posted")]
    Problem {
        /// The **Repository** the form is shown again for.
        repository: PublicRepository,
        /// Why not.
        #[source]
        refusal: NewProblemRefusal,
    },
    /// The **Member** left the site meanwhile.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Posts, at `now`, a **Solution** and the new **Problem** it addresses, both or neither (spec
/// #402, "Posting, step by step"). Afterwards the **Problem** is one like any other.
///
/// The rules are those of [`post_solution`](super::post_solution) and
/// [`post_problem`](crate::problems::application::post_problem), and the checks run in this order,
/// the first that fails answering: the **Member's** consent is to the Privacy notice in force;
/// they may write; they have a usable check of the **Repository**; the form names no **Problem** on
/// the site too; the **Repository** is no **Solution** already; the **Solution's** form keeps its rules,
/// whose **Categories** and **Tags** the **Problem** takes; the **Problem's** text keeps its own; no
/// cap on **Solutions** is reached; the **Member** did not already post the same **Problem**,
/// however long ago, a **Hidden** one included; no cap on **Problems** is reached; and the **Tags**
/// that do not exist yet fit the [`NewTagCap`], counted once for both.
///
/// The same **Repository** posted again with the same **Problem** within the
/// [`REPEAT_WINDOW`](crate::problems::REPEAT_WINDOW) is answered as [`PostedWithNewProblem::Repeat`], unless
/// a maintainer hid either since.
///
/// A post that fills a site-wide cap, of either kind, is stored, and the **Operator** is emailed
/// of each; a failed email changes nothing.
///
/// # Errors
///
/// [`PostWithNewProblemError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn post_solution_with_new_problem<M, C, S, T, O>(
    members: &M,
    checks: &C,
    solutions: &S,
    tag_pool: &T,
    operator: &O,
    request: PostWithNewProblemRequest<'_>,
    now: OffsetDateTime,
) -> Result<PostedWithNewProblem, PostWithNewProblemError>
where
    M: MemberRepository,
    C: RepositoryCheckRepository,
    S: SolutionRepository,
    T: TagRepository,
    O: OperatorEmailSender,
{
    let PostWithNewProblemRequest { solution, problem } = request;
    let member = solution.member;
    if !member.consent_is_current(solution.consent_version) {
        return Err(PostWithNewProblemError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(PostWithNewProblemError::Blocked);
    }
    let check = check_of(checks, &solution, now).await?;
    if solution.number.is_some() {
        return Err(match still_usable(check, now) {
            Some(repository) => PostWithNewProblemError::Problem {
                repository,
                refusal: NewProblemRefusal::AnotherChosen,
            },
            None => PostWithNewProblemError::Solution(SolutionRefusal::NoUsableCheck),
        });
    }
    let problem = Problem::new(
        problem.id,
        problem.title,
        problem.description,
        problem.place,
        now,
    );
    let already_posted = match &problem {
        Ok(problem) => visible_already_posted(checks, solutions, member.id(), problem).await?,
        Err(_) => None,
    };
    let repository = match new_repository(solutions, check, already_posted, member.id(), now)
        .await?
    {
        Ok(repository) => repository,
        Err(NothingToPost::Repeat(solution)) => return Ok(PostedWithNewProblem::Repeat(solution)),
        Err(NothingToPost::Refused(refusal)) => {
            // The same form sent at once may have stored both between the two looks above, the
            // Problem unseen by the first: once its Solution is found, its Problem is there too.
            if let (SolutionRefusal::AlreadyASolution { repository, .. }, Ok(problem), None) =
                (&refusal, &problem, already_posted)
                && let Some(number) =
                    visible_already_posted(checks, solutions, member.id(), problem).await?
                && let Some(existing) = solutions.with_repository(repository, Some(number)).await?
                && is_repeat(&existing, member.id(), now)
            {
                return Ok(PostedWithNewProblem::Repeat(existing.solution));
            }
            return Err(PostWithNewProblemError::Solution(refusal));
        }
    };
    let content = match judged_form(solutions, tag_pool, solution.typed_form()).await? {
        Ok(content) => content,
        Err(error) => {
            let error = Box::new(error);
            let refusal = SolutionRefusal::Form { repository, error };
            return Err(PostWithNewProblemError::Solution(refusal));
        }
    };
    let problem = match problem {
        Ok(problem) => problem,
        Err(error) => {
            let refusal = error.into();
            return Err(PostWithNewProblemError::Problem {
                repository,
                refusal,
            });
        }
    };
    let solution = NewSolution {
        id: solution.id,
        repository,
        content,
        posted_by: member.id(),
        posted_at: now,
    };
    let caps = PostingCaps::POSTS.in_force(member.consented_at(), now);
    store(solutions, operator, solution, problem, &caps).await
}

/// The number of the **Problem** `member_id` already posted with the text of `problem`, if anyone
/// can see it. A **Hidden** one makes no repeat, whose answer would say that it is on the site; it
/// is still a duplicate, which the write finds.
async fn visible_already_posted<C: RepositoryCheckRepository, S: SolutionRepository>(
    checks: &C,
    solutions: &S,
    member_id: MemberId,
    problem: &Problem,
) -> Result<Option<i64>, RepositoryError> {
    let Some(number) = solutions.problem_already_posted(member_id, problem).await? else {
        return Ok(None);
    };
    let visible = checks.visible_problem(number).await?;
    Ok(visible.map(|problem| problem.number))
}

/// Stores `solution` and `problem` unless one of `caps`, the cap on new **Tags** or what is on the
/// site by now refuses them, and emails the **Operator** of each site-wide cap filled.
async fn store<S: SolutionRepository, O: OperatorEmailSender>(
    solutions: &S,
    operator: &O,
    solution: NewSolution,
    problem: Problem,
    caps: &CapsInForce,
) -> Result<PostedWithNewProblem, PostWithNewProblemError> {
    let (member_id, now) = (solution.posted_by, solution.posted_at);
    let posting = solutions
        .post_with_new_problem(&solution, &problem, caps, &NewTagCap::at(now))
        .await?;
    let repository = solution.repository;
    let refusal = match posting {
        PostingWithNewProblem::Posted {
            solution: number,
            fills_solution_cap,
            problem: problem_number,
            fills_problem_cap,
        } => {
            tell_of_a_filled_cap(operator, PostKind::Solution, number, fills_solution_cap).await;
            tell_of_a_filled_cap(
                operator,
                PostKind::Problem,
                problem_number,
                fills_problem_cap,
            )
            .await;
            return Ok(PostedWithNewProblem::Stored {
                solution: NamedSolution {
                    number,
                    name: solution.content.text.name().to_owned(),
                },
                fills_solution_cap,
                problem: PostedProblem {
                    number: problem_number,
                    title: problem.title().to_owned(),
                },
                fills_problem_cap,
            });
        }
        // The same form sent twice at once: the other was stored since it was looked for.
        PostingWithNewProblem::AlreadyASolution(existing)
            if is_repeat(&existing, member_id, now) =>
        {
            return Ok(PostedWithNewProblem::Repeat(existing.solution));
        }
        PostingWithNewProblem::AlreadyASolution(existing) => {
            return Err(PostWithNewProblemError::Solution(already(
                existing, repository,
            )));
        }
        PostingWithNewProblem::SolutionCapReached(reached) => {
            let refusal = SolutionRefusal::CapReached(reached);
            return Err(PostWithNewProblemError::Solution(refusal));
        }
        PostingWithNewProblem::TagCapReached(reached) => {
            return Err(PostWithNewProblemError::Solution(
                SolutionRefusal::TagCapReached {
                    repository,
                    reached,
                },
            ));
        }
        PostingWithNewProblem::NoMember => return Err(PostWithNewProblemError::NoMember),
        PostingWithNewProblem::ProblemAlreadyPosted(number) => NewProblemRefusal::Duplicate(number),
        PostingWithNewProblem::ProblemCapReached(reached) => NewProblemRefusal::CapReached(reached),
    };
    Err(PostWithNewProblemError::Problem {
        repository,
        refusal,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryChecks, InMemorySolutions, a_solution_by};
    use super::super::ports::ExistingSolution;
    use super::super::solution_form::SolutionFormError;
    use super::*;
    use crate::members::application::OperatorEmail;
    use crate::members::application::fakes::{
        InMemoryMembers, InMemoryOperator, NOW, address, member,
    };
    use crate::members::{Block, Member};
    use crate::problems::application::ProblemRepository;
    use crate::problems::application::fakes::InMemoryProblems;
    use crate::problems::{CategoryChoice, CategoryError, Tag, TagError, Tags, Wait};
    use crate::reports::ReportReason;
    use crate::solutions::{AddressStatement, RepositoryHost, SolutionError};

    /// The version of the **Privacy notice** the fake **Members** consented to.
    const IN_FORCE: u32 = 1;
    const PROBLEM_ID: Uuid = Uuid::from_u128(8);
    const SOLUTION_ID: Uuid = Uuid::from_u128(9);
    const TITLE: &str = "No pharmacy opens at night";
    const DESCRIPTION: &str = "The nearest one is an hour away.";

    fn ana() -> Member {
        member(1, "ana")
    }

    fn beto() -> Member {
        member(2, "beto")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    fn blocked_ana() -> InMemoryMembers {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        site().with_block(&address("ana"), block)
    }

    /// The **Repository** of [`a_solution_by`].
    fn repository() -> PublicRepository {
        PublicRepository {
            host: RepositoryHost::GitHub,
            host_repository_id: 42,
            path: "Ana/mapa".to_owned(),
            licence: Some("MIT".to_owned()),
        }
    }

    /// Ana's check of [`repository`] asked for at `at`, on a site where anyone sees the
    /// **Problem** that takes the number 1.
    fn checked_at(at: OffsetDateTime) -> InMemoryChecks {
        InMemoryChecks::default()
            .with_problem(1, TITLE)
            .with_public(ana().id(), &repository(), at)
    }

    /// Ana posting the **Repository** she checked with a new **Problem**.
    fn request(ana: &Member) -> PostWithNewProblemRequest<'_> {
        PostWithNewProblemRequest {
            solution: PostSolutionRequest {
                member: ana,
                consent_version: IN_FORCE,
                id: SOLUTION_ID,
                number: None,
                repository: "https://github.com/ana/mapa",
                name: " Mapa  de farmacias ",
                description: "Shows which pharmacy is open tonight.",
                where_to_use: None,
                categories: &["salud", "movilidad"],
                tags: " Farmacias ,turnos",
            },
            problem: TypedProblem {
                id: PROBLEM_ID,
                title: "  No pharmacy opens\tat night ",
                description: DESCRIPTION,
                place: Some(" Guamaní,   Quito "),
            },
        }
    }

    fn post_telling(
        members: &InMemoryMembers,
        checks: &InMemoryChecks,
        solutions: &InMemorySolutions,
        operator: &InMemoryOperator,
        request: PostWithNewProblemRequest<'_>,
        now: OffsetDateTime,
    ) -> Result<PostedWithNewProblem, PostWithNewProblemError> {
        let tag_pool = InMemoryProblems::default().with_refused_tag("groseria");
        block_on(post_solution_with_new_problem(
            members, checks, solutions, &tag_pool, operator, request, now,
        ))
    }

    fn post_at(
        solutions: &InMemorySolutions,
        request: PostWithNewProblemRequest<'_>,
        now: OffsetDateTime,
    ) -> Result<PostedWithNewProblem, PostWithNewProblemError> {
        let operator = InMemoryOperator::default();
        post_telling(
            &site(),
            &checked_at(now),
            solutions,
            &operator,
            request,
            now,
        )
    }

    fn post(
        solutions: &InMemorySolutions,
        request: PostWithNewProblemRequest<'_>,
    ) -> Result<PostedWithNewProblem, PostWithNewProblemError> {
        post_at(solutions, request, NOW)
    }

    fn problem_refused(
        refusal: NewProblemRefusal,
    ) -> Result<PostedWithNewProblem, PostWithNewProblemError> {
        Err(PostWithNewProblemError::Problem {
            repository: repository(),
            refusal,
        })
    }

    fn solution_refused(
        refusal: SolutionRefusal,
    ) -> Result<PostedWithNewProblem, PostWithNewProblemError> {
        Err(PostWithNewProblemError::Solution(refusal))
    }

    /// What [`request`] leaves of the **Solution**, once it took the number 1.
    fn posted_as_1() -> NamedSolution {
        NamedSolution {
            number: 1,
            name: "Mapa de farmacias".to_owned(),
        }
    }

    /// How many **Solutions**, **Problems**, **Tags** and creations of Tags are stored.
    fn stored(solutions: &InMemorySolutions) -> (usize, usize, usize, usize) {
        let problems = solutions.problems();
        (
            solutions.solutions().len(),
            problems.posts().len(),
            problems.tags().len(),
            problems.tag_creations().len(),
        )
    }

    const NOTHING: (usize, usize, usize, usize) = (0, 0, 0, 0);
    const BOTH: (usize, usize, usize, usize) = (1, 1, 2, 2);

    /// **Problems** `member` posted at each moment of `at`, each with a text of its own but the
    /// one `text` gives.
    fn problems_by(
        member: &Member,
        text: Option<(&str, &str)>,
        at: &[OffsetDateTime],
    ) -> InMemoryProblems {
        let problems = InMemoryProblems::default();
        for (seed, posted_at) in (100_u128..).zip(at) {
            let own = format!("Another Problem {seed}");
            let (title, description) = text.unwrap_or((&own, "It is one."));
            let id = Uuid::from_u128(seed);
            let problem = Problem::new(id, title, description, None, *posted_at).unwrap();
            block_on(
                problems.post(
                    &problem,
                    &CategoryChoice::new(&["otro"], &["otro"]).unwrap(),
                    &Tags::default(),
                    member.id(),
                    // In force when no post before it counts any more.
                    &PostingCaps::per_member(u32::MAX, u32::MAX, u32::MAX)
                        .in_force(*posted_at, *posted_at),
                    &NewTagCap::at(*posted_at),
                ),
            )
            .unwrap();
        }
        problems
    }

    #[test]
    fn both_are_stored_the_one_addressing_the_other_and_filed_alike() {
        let ana = ana();
        let solutions = InMemorySolutions::default();

        let posted = post(&solutions, request(&ana));

        assert_eq!(
            posted,
            Ok(PostedWithNewProblem::Stored {
                solution: posted_as_1(),
                fills_solution_cap: None,
                problem: PostedProblem {
                    number: 1,
                    title: TITLE.to_owned(),
                },
                fills_problem_cap: None,
            })
        );
        let (solution, addressed) = solutions.solutions().remove(0);
        assert_eq!(addressed, [1]);
        assert_eq!((solution.id, solution.posted_by), (SOLUTION_ID, ana.id()));
        let problem = solutions.problems().posts().remove(0);
        assert_eq!(
            problem.problem,
            Problem::new(PROBLEM_ID, TITLE, DESCRIPTION, Some("Guamaní, Quito"), NOW).unwrap()
        );
        assert_eq!(problem.posted_by, ana.id());
        assert_eq!(problem.categories, ["movilidad", "salud"]);
        assert_eq!(problem.categories, solution.content.categories.slugs());
        let tags = solution.content.tags;
        let displays: Vec<_> = tags.as_slice().iter().map(Tag::display).collect();
        assert_eq!(problem.tags, displays);
        assert_eq!(stored(&solutions), BOTH);
    }

    /// Everything is wrong at first, and each step puts right what the one before was refused
    /// for, so each refusal wins over all that come after it.
    #[test]
    fn the_first_check_that_fails_answers_and_neither_is_stored() {
        let ana = ana();
        let mut typed = request(&ana);
        typed.solution.consent_version = IN_FORCE + 1;
        typed.solution.number = Some(1);
        typed.solution.name = " ";
        typed.problem.title = " ";
        let refuses = |members: &InMemoryMembers, checks: &InMemoryChecks, typed, expected| {
            let solutions = InMemorySolutions::default();
            let operator = InMemoryOperator::default();
            let posted = post_telling(members, checks, &solutions, &operator, typed, NOW);
            assert_eq!(posted, expected);
            assert_eq!(stored(&solutions), NOTHING, "{expected:?}");
        };
        let lapsed = checked_at(NOW - Duration::HOUR);

        refuses(
            &blocked_ana(),
            &lapsed,
            typed,
            Err(PostWithNewProblemError::ConsentNotCurrent),
        );
        typed.solution.consent_version = IN_FORCE;
        refuses(
            &blocked_ana(),
            &lapsed,
            typed,
            Err(PostWithNewProblemError::Blocked),
        );
        let no_check = solution_refused(SolutionRefusal::NoUsableCheck);
        refuses(&site(), &lapsed, typed, no_check.clone());
        refuses(
            &site(),
            &checked_at(NOW),
            typed,
            problem_refused(NewProblemRefusal::AnotherChosen),
        );
        typed.solution.number = None;
        refuses(&site(), &lapsed, typed, no_check);
        refuses(
            &site(),
            &checked_at(NOW),
            typed,
            solution_refused(SolutionRefusal::Form {
                repository: repository(),
                error: Box::new(SolutionError::BlankName.into()),
            }),
        );
        typed.solution.name = "Mapa";
        refuses(
            &site(),
            &checked_at(NOW),
            typed,
            problem_refused(ProblemError::BlankTitle.into()),
        );
    }

    #[test]
    fn each_rule_of_a_problem_refuses_both() {
        let ana = ana();
        let sound = request(&ana).problem;
        let (title, description) = ("a".repeat(121), "a".repeat(5_001));
        for (problem, error) in [
            (
                TypedProblem {
                    title: " ",
                    ..sound
                },
                ProblemError::BlankTitle,
            ),
            (
                TypedProblem {
                    title: &title,
                    ..sound
                },
                ProblemError::TitleTooLong,
            ),
            (
                TypedProblem {
                    description: "\n \n",
                    ..sound
                },
                ProblemError::BlankDescription,
            ),
            (
                TypedProblem {
                    description: &description,
                    ..sound
                },
                ProblemError::DescriptionTooLong,
            ),
            (
                TypedProblem {
                    place: Some(&title[..81]),
                    ..sound
                },
                ProblemError::PlaceTooLong,
            ),
        ] {
            let solutions = InMemorySolutions::default();

            let posted = post(
                &solutions,
                PostWithNewProblemRequest {
                    problem,
                    ..request(&ana)
                },
            );

            assert_eq!(posted, problem_refused(error.into()));
            assert_eq!(stored(&solutions), NOTHING);
        }
    }

    #[test]
    fn each_rule_of_a_solution_refuses_both() {
        let ana = ana();
        let sound = request(&ana).solution;
        let (name, description) = ("a".repeat(121), "a".repeat(5_001));
        let typed = |name, description| PostSolutionRequest {
            name,
            description,
            ..sound
        };
        let filed = |categories| PostSolutionRequest {
            categories,
            ..sound
        };
        let tagged = |tags| PostSolutionRequest { tags, ..sound };
        let cases: [(_, SolutionFormError); 9] = [
            (typed(" ", "a"), SolutionError::BlankName.into()),
            (typed(&name, "a"), SolutionError::NameTooLong.into()),
            (typed("a", " "), SolutionError::BlankDescription.into()),
            (
                typed("a", &description),
                SolutionError::DescriptionTooLong.into(),
            ),
            (filed(&[]), CategoryError::NoneChosen.into()),
            (
                filed(&["salud", "basura", "movilidad", "economia"]),
                CategoryError::TooMany.into(),
            ),
            (
                filed(&["salud", "otro"]),
                CategoryError::OtherWithAnother.into(),
            ),
            (tagged("a1,a2,a3,a4,a5,a6,a7"), TagError::TooMany.into()),
            (
                tagged("a1, Grosería"),
                TagError::Unavailable {
                    tag: "grosería".to_owned(),
                }
                .into(),
            ),
        ];
        for (solution, error) in cases {
            let solutions = InMemorySolutions::default();

            let posted = post(
                &solutions,
                PostWithNewProblemRequest {
                    solution,
                    ..request(&ana)
                },
            );

            let (repository, error) = (repository(), Box::new(error));
            let refusal = SolutionRefusal::Form { repository, error };
            assert_eq!(posted, solution_refused(refusal));
            assert_eq!(stored(&solutions), NOTHING);
        }
    }

    #[test]
    fn a_repository_that_is_a_solution_already_refuses_both() {
        let ana = ana();
        let long_ago = NOW - Duration::minutes(10);
        for (solutions, refusal) in [
            (
                InMemorySolutions::default().with_solution(a_solution_by(beto().id(), NOW), 7),
                SolutionRefusal::AlreadyASolution {
                    solution: Box::new(NamedSolution {
                        number: 1,
                        name: "Mapa".to_owned(),
                    }),
                    repository: repository(),
                },
            ),
            (
                InMemorySolutions::default()
                    .with_solution(a_solution_by(ana.id(), long_ago), 7)
                    .all_hidden(),
                SolutionRefusal::Hidden,
            ),
        ] {
            let posted = post(&solutions, request(&ana));

            assert_eq!(posted, solution_refused(refusal));
            assert_eq!(stored(&solutions), (1, 0, 0, 0));
        }
    }

    /// A moment past Ana's first day, which started at [`NOW`].
    fn settled() -> OffsetDateTime {
        NOW + Duration::days(30)
    }

    #[test]
    fn either_cap_reached_refuses_both_and_each_kind_is_counted_apart() {
        let ana = ana();
        let now = settled();
        let hours_ago: Vec<_> = (1..=5).map(|n| now - Duration::hours(n)).collect();
        let reached = CapReached::PerDay(Wait::Hours(19));
        let with = |posted_solutions: &[OffsetDateTime], posted_problems: &[OffsetDateTime]| {
            InMemorySolutions::default()
                .with_removed_at(ana.id(), posted_solutions.iter().copied())
                .beside(problems_by(&ana, None, posted_problems))
        };

        let solutions_used_up = with(&hours_ago, &[]);
        let problems_used_up = with(&[], &hours_ago);
        let one_left_of_each = with(&hours_ago[..4], &hours_ago[..4]);

        assert_eq!(
            post_at(&solutions_used_up, request(&ana), now),
            solution_refused(SolutionRefusal::CapReached(reached))
        );
        assert_eq!(stored(&solutions_used_up), NOTHING);
        assert_eq!(
            post_at(&problems_used_up, request(&ana), now),
            problem_refused(NewProblemRefusal::CapReached(reached))
        );
        assert_eq!(stored(&problems_used_up), (0, 5, 0, 0));
        assert!(post_at(&one_left_of_each, request(&ana), now).is_ok());
        assert_eq!(stored(&one_left_of_each), (1, 5, 2, 2));
    }

    #[test]
    fn a_problem_the_member_already_posted_refuses_both_and_is_named_however_long_ago() {
        let ana = ana();
        let text = Some((TITLE, DESCRIPTION));
        for ago in [Duration::minutes(2), Duration::days(20)] {
            let on_the_site = problems_by(&ana, text, &[settled() - ago]);
            let solutions = InMemorySolutions::default().beside(on_the_site);

            let posted = post_at(&solutions, request(&ana), settled());

            assert_eq!(posted, problem_refused(NewProblemRefusal::Duplicate(1)));
            assert_eq!(stored(&solutions), (0, 1, 0, 0));
        }
        let anothers = problems_by(&beto(), text, &[NOW]);
        let solutions = InMemorySolutions::default().beside(anothers);
        assert!(post(&solutions, request(&ana)).is_ok());
    }

    #[test]
    fn new_tags_past_the_cap_refuse_both_and_one_on_both_posts_counts_once() {
        let ana = ana();
        let with_created = |count| {
            let problems = (0..count).fold(InMemoryProblems::default(), |problems, _| {
                problems.with_tag_created(ana.id(), NOW - Duration::HOUR)
            });
            InMemorySolutions::default().beside(problems)
        };
        let (past_it, just_fits) = (with_created(19), with_created(18));

        let refused = post(&past_it, request(&ana));
        let allowed = post(&just_fits, request(&ana));

        let Err(PostWithNewProblemError::Solution(SolutionRefusal::TagCapReached {
            reached, ..
        })) = refused
        else {
            panic!("the cap on new Tags did not refuse it: {refused:?}");
        };
        assert_eq!(reached.hours(), 23);
        assert_eq!(stored(&past_it), (0, 0, 0, 19));
        assert!(allowed.is_ok(), "{allowed:?}");
        assert_eq!(stored(&just_fits), (1, 1, 2, 20));
    }

    #[test]
    fn a_repeat_within_10_minutes_is_a_success_and_stores_nothing_more() {
        let ana = ana();
        let solutions = InMemorySolutions::default();
        post(&solutions, request(&ana)).unwrap();
        let last_moment = NOW + Duration::minutes(10) - Duration::SECOND;
        let again = |checks: &InMemoryChecks, typed, now| {
            let operator = InMemoryOperator::default();
            post_telling(&site(), checks, &solutions, &operator, typed, now)
        };
        let mut other_problem = request(&ana);
        other_problem.problem.title = "Another one";
        let already = solution_refused(SolutionRefusal::AlreadyASolution {
            solution: Box::new(posted_as_1()),
            repository: repository(),
        });

        // The second check lapsed between the two posts.
        for checked in [NOW, last_moment - Duration::minutes(69)] {
            let repeated = again(&checked_at(checked), request(&ana), last_moment);
            assert_eq!(repeated, Ok(PostedWithNewProblem::Repeat(posted_as_1())));
        }
        let later = again(
            &checked_at(NOW),
            request(&ana),
            last_moment + Duration::SECOND,
        );
        assert_eq!(
            later,
            solution_refused(SolutionRefusal::AlreadyAddresses(posted_as_1()))
        );
        assert_eq!(again(&checked_at(NOW), other_problem, last_moment), already);
        // Once a maintainer hid the Problem, nobody sees it.
        let hidden = InMemoryChecks::default().with_public(ana.id(), &repository(), NOW);
        assert_eq!(again(&hidden, request(&ana), last_moment), already);
        assert_eq!(stored(&solutions), BOTH);
    }

    /// The other one is stored between the look for its **Problem** and the look for its
    /// **Repository**.
    #[test]
    fn the_same_form_sent_at_once_is_a_repeat_whichever_part_of_the_first_is_seen() {
        let ana = ana();
        let solutions = InMemorySolutions::default();
        post(&solutions, request(&ana)).unwrap();

        solutions.problem_not_yet_seen();
        let again = post(&solutions, request(&ana));

        assert_eq!(again, Ok(PostedWithNewProblem::Repeat(posted_as_1())));
    }

    #[test]
    fn what_changes_on_the_site_while_both_are_posted_answers_as_if_it_had_been_so_before() {
        let ana = ana();
        let stored_by = |poster: &Member| {
            PostingWithNewProblem::AlreadyASolution(ExistingSolution {
                solution: posted_as_1(),
                hidden: false,
                statement: Some(AddressStatement {
                    said_by: Some(poster.id()),
                    said_at: NOW,
                }),
            })
        };
        for (meanwhile, expected) in [
            (
                PostingWithNewProblem::NoMember,
                Err(PostWithNewProblemError::NoMember),
            ),
            (
                stored_by(&ana),
                Ok(PostedWithNewProblem::Repeat(posted_as_1())),
            ),
            (
                stored_by(&beto()),
                solution_refused(SolutionRefusal::AlreadyAddresses(posted_as_1())),
            ),
        ] {
            let solutions = InMemorySolutions::default().meanwhile_with_a_problem(meanwhile);

            assert_eq!(post(&solutions, request(&ana)), expected);
            assert_eq!(stored(&solutions), NOTHING);
        }
    }

    #[test]
    fn the_operator_is_told_of_the_site_wide_cap_of_each_kind_it_fills_and_a_failed_email_fails_nothing()
     {
        let ana = ana();
        let now = settled();
        let almost_full = || {
            let earlier = vec![now - Duration::minutes(20); 59];
            InMemorySolutions::default()
                .with_removed_at(beto().id(), earlier.iter().copied())
                .beside(problems_by(&beto(), None, &earlier))
        };
        let operator = InMemoryOperator::default();
        let failing = InMemoryOperator::default();
        failing.fail();
        let post = |operator: &InMemoryOperator| {
            let checks = checked_at(now);
            post_telling(
                &site(),
                &checks,
                &almost_full(),
                operator,
                request(&ana),
                now,
            )
        };

        let posted = post(&operator);
        let untold = post(&failing);

        let Ok(PostedWithNewProblem::Stored {
            fills_solution_cap: Some(cap),
            fills_problem_cap,
            ..
        }) = posted
        else {
            panic!("both were not stored filling the caps: {posted:?}");
        };
        assert_eq!((cap.limit(), fills_problem_cap), (60, Some(cap)));
        let filled = |kind| OperatorEmail::PostingCapFilled {
            kind,
            number: 60,
            cap,
        };
        assert_eq!(
            operator.told(),
            [filled(PostKind::Solution), filled(PostKind::Problem)]
        );
        assert_eq!(untold, posted);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let solutions = InMemorySolutions::default();
        solutions.fail();

        let posted = post(&solutions, request(&ana));

        assert_eq!(
            posted,
            Err(PostWithNewProblemError::Repository(RepositoryError))
        );
    }
}
