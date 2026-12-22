use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{
    ExistingSolution, NamedSolution, NewSolution, ProposalProblem, PublicCheck, PublicRepository,
    RepositoryCheckRepository, SolutionPosting, SolutionRepository,
};
use super::solution_form::{SolutionFormError, TypedForm, judged_form};
use crate::members::application::{
    MemberRepository, OperatorEmail, OperatorEmailSender, RepositoryError, may_write,
};
use crate::members::{Member, MemberId};
use crate::problems::application::TagRepository;
use crate::problems::{
    CapReached, CapsInForce, NewTagCap, PostKind, PostingCap, PostingCaps, REPEAT_WINDOW,
    TagCapReached,
};
use crate::solutions::{CHECK_USABLE_FOR, RepositoryAddress};

/// A **Member** posting a **Solution** for a **Problem**, the second step of proposing it, whether
/// it started from the **Problem** or from the **Repository**.
#[derive(Debug, Clone, Copy)]
pub struct PostSolutionRequest<'a> {
    /// The **Member** who posts it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The id the new **Solution** takes, issued by the caller.
    pub id: Uuid,
    /// The public number of the **Problem** it addresses (ADR 0018), or `None` when the **Member**
    /// chose none, which [`post_solution`] refuses and
    /// [`post_solution_with_new_problem`](super::post_solution_with_new_problem) requires.
    pub number: Option<i64>,
    /// The address of its **Repository**, which only finds the **Member's** check of it: every
    /// fact stored is the check's.
    pub repository: &'a str,
    /// The name, as typed.
    pub name: &'a str,
    /// The description, as typed.
    pub description: &'a str,
    /// **Where to use it**, as typed, if the form had one.
    pub where_to_use: Option<&'a str>,
    /// The slugs of the **Categories** ticked, in any order.
    pub categories: &'a [&'a str],
    /// The **Tags**, as typed in their one field, separated by commas.
    pub tags: &'a str,
}

impl<'a> PostSolutionRequest<'a> {
    /// What the **Member** typed and ticked of the **Solution** itself.
    pub(super) const fn typed_form(&self) -> TypedForm<'a> {
        TypedForm {
            name: self.name,
            description: self.description,
            where_to_use: self.where_to_use,
            categories: self.categories,
            tags: self.tags,
        }
    }
}

/// What became of a post that was not refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolutionPosted {
    /// `solution` was stored, and that it addresses `problem`.
    Stored {
        /// The **Problem** it was posted for.
        problem: ProposalProblem,
        /// The **Solution**, by the number it took.
        solution: NamedSolution,
        /// The site-wide cap it filled, if it filled one: posting **Solutions** is closed for
        /// everyone until the window rolls over, and the **Operator** was told.
        fills_site_cap: Option<PostingCap>,
    },
    /// The **Member** posted the same **Repository** for `problem` within the
    /// [`REPEAT_WINDOW`], and it is not **Hidden**; nothing was stored.
    Repeat {
        /// The **Problem** it was posted for.
        problem: ProposalProblem,
        /// The **Solution** the first post stored.
        solution: NamedSolution,
    },
}

/// Why a **Solution** was not posted, when the **Member** may post and the **Problem** is one on the
/// site or a new one.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SolutionRefusal {
    /// The **Member** has no check of the **Repository** from the last hour that found it
    /// public, so they must take the first step again.
    #[error("the Member has no usable check of the Repository")]
    NoUsableCheck,
    /// What was typed or ticked breaks a rule. The **Repository** is the one checked.
    #[error("the form of the Solution breaks a rule")]
    Form {
        /// The **Repository** the second step is shown again for.
        repository: PublicRepository,
        /// The rule broken, boxed to keep the error small.
        #[source]
        error: Box<SolutionFormError>,
    },
    /// The **Repository** is this **Solution**, which already addresses the **Problem**.
    #[error("the Solution already addresses the Problem")]
    AlreadyAddresses(NamedSolution),
    /// The **Repository** is a **Solution** that does not address the **Problem** yet, which
    /// the second step may offer to say.
    #[error("the Repository is a Solution already")]
    AlreadyASolution {
        /// The **Solution** it is, boxed to keep the error small.
        solution: Box<NamedSolution>,
        /// The **Repository** the second step is shown again for.
        repository: PublicRepository,
    },
    /// The **Repository** is a **Hidden** **Solution**, its poster told no more than anyone.
    #[error("the Repository is a Hidden Solution")]
    Hidden,
    /// A cap on posting **Solutions**, of the whole site or of the **Member**, is reached
    /// (ADR 0019).
    #[error("a posting cap is reached")]
    CapReached(CapReached),
    /// The **Tags** the post would create pass the **Member's** cap on new Tags, which counts those
    /// they created on **Problems** too (ADR 0019).
    #[error("the cap on new Tags is reached")]
    TagCapReached {
        /// The **Repository** the second step is shown again for.
        repository: PublicRepository,
        /// How long until they fit.
        reached: TagCapReached,
    },
}

/// Why a **Solution** was not posted. Nothing was stored.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PostSolutionError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept
    /// again first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// The **Member** chose no **Problem**, and a **Solution** answers one.
    #[error("no Problem was chosen")]
    NoProblemChosen {
        /// The **Repository** the second step may be shown again for; `None` when the **Member**
        /// has no usable check of it, so they must take the first step again.
        checked: Option<PublicRepository>,
    },
    /// No **Problem** anyone can see has the number, as when it became **Hidden** or **Removed**
    /// between the two steps.
    #[error("no Problem anyone can see has the number")]
    NoProblem {
        /// As in [`PostSolutionError::NoProblemChosen`].
        checked: Option<PublicRepository>,
    },
    /// The **Solution** may not be posted for `problem`.
    #[error("the Solution may not be posted")]
    Refused {
        /// The **Problem** it was proposed for.
        problem: ProposalProblem,
        /// Why not.
        #[source]
        refusal: SolutionRefusal,
    },
    /// The **Member** left the site meanwhile.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Posts, at `now`, the **Solution** a **Member** proposes for a **Problem**, with the statement
/// that it addresses it (spec #333, "Proposing, step by step"; ADR 0025). No host is asked: the
/// **Member's** check of the first step answers for the **Repository**.
///
/// The checks run in this order, and the first that fails answers: the Member's consent is to
/// the Privacy notice in force; they may write, as [`may_write`] answers; they chose a
/// **Problem**, and one anyone can see has the number; the Member checked the Repository within [`CHECK_USABLE_FOR`] and it
/// was public; it is no **Solution** already; what they typed keeps the rules of
/// [`SolutionText`](crate::solutions::SolutionText), then the **Categories** ticked and the **Tags**
/// typed those of a **Problem's** (ADR 0027); no cap of [`PostingCaps::POSTS`] is reached, counted
/// from the **Solutions** and the records of **Removed** ones, apart from **Problems** (ADR 0019);
/// and the Tags that do not exist yet fit the [`NewTagCap`], counted with those on **Problems**.
///
/// A Repository the same Member posted for the same Problem within the [`REPEAT_WINDOW`] is
/// answered as [`SolutionPosted::Repeat`], whatever the text, and even when the check it was
/// posted with has lapsed since.
///
/// The Solution that fills a site-wide cap is stored, and the **Operator** is emailed; a failed
/// email changes nothing, since the Solution is posted whether or not they hear of it.
///
/// # Errors
///
/// [`PostSolutionError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn post_solution<M, C, S, T, O>(
    members: &M,
    checks: &C,
    solutions: &S,
    tag_pool: &T,
    operator: &O,
    request: PostSolutionRequest<'_>,
    now: OffsetDateTime,
) -> Result<SolutionPosted, PostSolutionError>
where
    M: MemberRepository,
    C: RepositoryCheckRepository,
    S: SolutionRepository,
    T: TagRepository,
    O: OperatorEmailSender,
{
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(PostSolutionError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(PostSolutionError::Blocked);
    }
    let problem = match request.number {
        Some(number) => checks.visible_problem(number).await?,
        None => None,
    };
    let check = check_of(checks, &request, now).await?;
    let Some(problem) = problem else {
        let checked = still_usable(check, now);
        return Err(match request.number {
            Some(_) => PostSolutionError::NoProblem { checked },
            None => PostSolutionError::NoProblemChosen { checked },
        });
    };
    let number = Some(problem.number);
    let repository = match new_repository(solutions, check, number, member.id(), now).await? {
        Ok(repository) => repository,
        Err(NothingToPost::Repeat(solution)) => {
            return Ok(SolutionPosted::Repeat { problem, solution });
        }
        Err(NothingToPost::Refused(refusal)) => return refused(problem, refusal),
    };
    let content = match judged_form(solutions, tag_pool, request.typed_form()).await? {
        Ok(content) => content,
        Err(error) => {
            let error = Box::new(error);
            return refused(problem, SolutionRefusal::Form { repository, error });
        }
    };
    let solution = NewSolution {
        id: request.id,
        repository,
        content,
        posted_by: member.id(),
        posted_at: now,
    };
    let caps = PostingCaps::POSTS.in_force(member.consented_at(), now);
    store(solutions, operator, problem, solution, &caps).await
}

/// Stores `solution` for `problem` unless `caps` or the cap on new **Tags** refuses it, or its
/// **Repository** became a **Solution** meanwhile, and emails the **Operator** when it fills a
/// site-wide cap.
async fn store<S: SolutionRepository, O: OperatorEmailSender>(
    solutions: &S,
    operator: &O,
    problem: ProposalProblem,
    solution: NewSolution,
    caps: &CapsInForce,
) -> Result<SolutionPosted, PostSolutionError> {
    let (member_id, now) = (solution.posted_by, solution.posted_at);
    let new_tags = NewTagCap::at(now);
    match solutions
        .post(&solution, problem.number, caps, &new_tags)
        .await?
    {
        SolutionPosting::Posted {
            number,
            fills_site_cap,
        } => {
            tell_of_a_filled_cap(operator, PostKind::Solution, number, fills_site_cap).await;
            Ok(SolutionPosted::Stored {
                problem,
                solution: NamedSolution {
                    number,
                    name: solution.content.text.name().to_owned(),
                },
                fills_site_cap,
            })
        }
        // Another post of the Repository was stored since it was looked for.
        SolutionPosting::AlreadyASolution(existing) if is_repeat(&existing, member_id, now) => {
            Ok(SolutionPosted::Repeat {
                problem,
                solution: existing.solution,
            })
        }
        SolutionPosting::AlreadyASolution(existing) => {
            refused(problem, already(existing, solution.repository))
        }
        SolutionPosting::CapReached(reached) => {
            refused(problem, SolutionRefusal::CapReached(reached))
        }
        SolutionPosting::TagCapReached(reached) => {
            let repository = solution.repository;
            refused(
                problem,
                SolutionRefusal::TagCapReached {
                    repository,
                    reached,
                },
            )
        }
        SolutionPosting::NoProblem => Err(PostSolutionError::NoProblem {
            checked: Some(solution.repository),
        }),
        SolutionPosting::NoMember => Err(PostSolutionError::NoMember),
    }
}

/// Emails the **Operator** that the post of `kind` numbered `number` filled `cap`, if it filled
/// one.
pub(super) async fn tell_of_a_filled_cap<O: OperatorEmailSender>(
    operator: &O,
    kind: PostKind,
    number: i64,
    cap: Option<PostingCap>,
) {
    if let Some(cap) = cap {
        let email = OperatorEmail::PostingCapFilled { kind, number, cap };
        // A failed email fails nothing: the sender logged why, and the post stands.
        let _ = operator.tell_operator(&email).await;
    }
}

/// The **Member's** latest check that found the **Repository** of `request` public, as far back
/// as a post repeated now may have used one.
pub(super) async fn check_of<C: RepositoryCheckRepository>(
    checks: &C,
    request: &PostSolutionRequest<'_>,
    now: OffsetDateTime,
) -> Result<Option<PublicCheck>, RepositoryError> {
    let Ok(address) = RepositoryAddress::new(request.repository) else {
        return Ok(None);
    };
    let after = now - CHECK_USABLE_FOR - REPEAT_WINDOW;
    checks
        .latest_public(request.member.id(), &address, after)
        .await
}

/// Whether `check` no longer serves a post at `now`.
fn has_lapsed(check: &PublicCheck, now: OffsetDateTime) -> bool {
    now - check.checked_at >= CHECK_USABLE_FOR
}

/// The **Repository** of `check`, if the form may be shown again for it at `now`.
pub(super) fn still_usable(
    check: Option<PublicCheck>,
    now: OffsetDateTime,
) -> Option<PublicRepository> {
    check
        .filter(|check| !has_lapsed(check, now))
        .map(|check| check.repository)
}

/// Why the **Repository** a **Member** posts is not one to store a **Solution** for.
pub(super) enum NothingToPost {
    /// They posted this **Solution** moments before, for the same **Problem**.
    Repeat(NamedSolution),
    /// It may not be posted.
    Refused(SolutionRefusal),
}

/// The **Repository** of `check`, when it still serves at `now` and is no **Solution** yet: what
/// `member_id` posts a **Solution** of, for the **Problem** numbered `problem` or for one not on
/// the site.
///
/// A repeat is looked for first, since the check it was posted with may have lapsed since.
pub(super) async fn new_repository<S: SolutionRepository>(
    solutions: &S,
    check: Option<PublicCheck>,
    problem: Option<i64>,
    member_id: MemberId,
    now: OffsetDateTime,
) -> Result<Result<PublicRepository, NothingToPost>, RepositoryError> {
    let Some(check) = check else {
        return Ok(Err(NothingToPost::Refused(SolutionRefusal::NoUsableCheck)));
    };
    let lapsed = has_lapsed(&check, now);
    let repository = check.repository;
    let existing = solutions.with_repository(&repository, problem).await?;
    Ok(match existing {
        Some(existing) if is_repeat(&existing, member_id, now) => {
            Err(NothingToPost::Repeat(existing.solution))
        }
        _ if lapsed => Err(NothingToPost::Refused(SolutionRefusal::NoUsableCheck)),
        Some(existing) => Err(NothingToPost::Refused(already(existing, repository))),
        None => Ok(repository),
    })
}

/// Whether posting what is already `existing` is `member_id` sending the same form twice: they
/// just said themselves that it addresses the **Problem**. A **Hidden** one is never a repeat,
/// since its poster would be told it is on the site.
pub(super) fn is_repeat(
    existing: &ExistingSolution,
    member_id: MemberId,
    now: OffsetDateTime,
) -> bool {
    !existing.hidden
        && existing
            .statement
            .is_some_and(|statement| statement.is_repeated_by(member_id, now))
}

/// Why `repository`, which is already `existing`, is not posted again.
pub(super) fn already(existing: ExistingSolution, repository: PublicRepository) -> SolutionRefusal {
    if existing.hidden {
        SolutionRefusal::Hidden
    } else if existing.statement.is_some() {
        SolutionRefusal::AlreadyAddresses(existing.solution)
    } else {
        SolutionRefusal::AlreadyASolution {
            solution: Box::new(existing.solution),
            repository,
        }
    }
}

fn refused(
    problem: ProposalProblem,
    refusal: SolutionRefusal,
) -> Result<SolutionPosted, PostSolutionError> {
    Err(PostSolutionError::Refused { problem, refusal })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryChecks, InMemorySolutions};
    use super::super::ports::SolutionContent;
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{
        InMemoryMembers, InMemoryOperator, NOW, address, member,
    };
    use crate::problems::application::fakes::InMemoryProblems;
    use crate::problems::{CategoryChoice, CategoryError, Tag, TagError, Tags, Wait};
    use crate::reports::ReportReason;
    use crate::solutions::{AddressStatement, RepositoryHost, SolutionError, SolutionText};

    /// The version of the **Privacy notice** the fake **Members** consented to.
    const IN_FORCE: u32 = 1;
    const SOLUTION_ID: Uuid = Uuid::from_u128(9);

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

    fn the_problem() -> ProposalProblem {
        ProposalProblem {
            number: 1,
            title: "No pharmacy opens at night".to_owned(),
        }
    }

    fn repository() -> PublicRepository {
        PublicRepository {
            host: RepositoryHost::GitHub,
            host_repository_id: 42,
            path: "Ana/mapa".to_owned(),
            licence: Some("MIT".to_owned()),
        }
    }

    /// The **Problems** numbered 1 and 2, and no check.
    fn no_checks() -> InMemoryChecks {
        InMemoryChecks::default()
            .with_problem(1, &the_problem().title)
            .with_problem(2, "The park has no light")
    }

    /// The same, and Ana's check of [`repository`] asked for `ago`.
    fn checked(ago: Duration) -> InMemoryChecks {
        no_checks().with_public(ana().id(), &repository(), NOW - ago)
    }

    fn just_checked() -> InMemoryChecks {
        checked(Duration::minutes(5))
    }

    /// Ana posting the **Repository** she checked for the **Problem** numbered 1.
    fn request(ana: &Member) -> PostSolutionRequest<'_> {
        PostSolutionRequest {
            member: ana,
            consent_version: IN_FORCE,
            id: SOLUTION_ID,
            number: Some(1),
            repository: "https://github.com/ana/mapa",
            name: " Mapa  de farmacias ",
            description: "Shows which pharmacy is open tonight.",
            where_to_use: Some("mapa.example.org"),
            categories: &["salud"],
            tags: " Farmacias ,turnos",
        }
    }

    /// The **Solution** [`request`] leaves, posted by `posted_by` at `posted_at`.
    fn solution(posted_by: &Member, posted_at: OffsetDateTime) -> NewSolution {
        NewSolution {
            id: SOLUTION_ID,
            repository: repository(),
            content: SolutionContent {
                text: SolutionText::new(
                    "Mapa de farmacias",
                    "Shows which pharmacy is open tonight.",
                    Some("https://mapa.example.org"),
                )
                .unwrap(),
                categories: CategoryChoice::new(&["salud"], &["salud"]).unwrap(),
                tags: Tags::from_field("farmacias, turnos").unwrap(),
            },
            posted_by: posted_by.id(),
            posted_at,
        }
    }

    fn post(
        members: &InMemoryMembers,
        checks: &InMemoryChecks,
        solutions: &InMemorySolutions,
        request: PostSolutionRequest<'_>,
    ) -> Result<SolutionPosted, PostSolutionError> {
        let operator = InMemoryOperator::default();
        post_telling(members, checks, solutions, &operator, request, NOW)
    }

    /// The same at `now`, telling `operator` what they should hear of.
    fn post_telling(
        members: &InMemoryMembers,
        checks: &InMemoryChecks,
        solutions: &InMemorySolutions,
        operator: &InMemoryOperator,
        request: PostSolutionRequest<'_>,
        now: OffsetDateTime,
    ) -> Result<SolutionPosted, PostSolutionError> {
        let tag_pool = InMemoryProblems::default()
            .with_refused_tag("groseria")
            .with_merged_tag("botica", "farmacias");
        block_on(post_solution(
            members, checks, solutions, &tag_pool, operator, request, now,
        ))
    }

    fn refused_with(refusal: SolutionRefusal) -> Result<SolutionPosted, PostSolutionError> {
        Err(PostSolutionError::Refused {
            problem: the_problem(),
            refusal,
        })
    }

    /// What [`request`] leaves, once it took the number 1.
    fn posted_as_1() -> NamedSolution {
        NamedSolution {
            number: 1,
            name: "Mapa de farmacias".to_owned(),
        }
    }

    fn repeat() -> Result<SolutionPosted, PostSolutionError> {
        Ok(SolutionPosted::Repeat {
            problem: the_problem(),
            solution: posted_as_1(),
        })
    }

    #[test]
    fn a_solution_is_stored_with_its_problem_its_text_cleaned_and_its_repository_the_checks() {
        let ana = ana();
        let solutions = InMemorySolutions::default();

        let posted = post(&site(), &just_checked(), &solutions, request(&ana));

        assert_eq!(
            posted,
            Ok(SolutionPosted::Stored {
                problem: the_problem(),
                solution: posted_as_1(),
                fills_site_cap: None,
            })
        );
        assert_eq!(solutions.solutions(), [(solution(&ana, NOW), vec![1])]);
    }

    /// Everything is wrong at first, and each step puts right what the one before was refused
    /// for, so each refusal wins over all that come after it.
    #[test]
    fn the_first_check_that_fails_answers_and_nothing_is_stored() {
        let ana = ana();
        let everything_wrong = PostSolutionRequest {
            consent_version: IN_FORCE + 1,
            number: Some(3),
            name: " ",
            ..request(&ana)
        };
        let consented = PostSolutionRequest {
            consent_version: IN_FORCE,
            ..everything_wrong
        };
        let on_a_problem = PostSolutionRequest {
            number: Some(1),
            ..consented
        };

        for (members, checks, request, expected) in [
            (
                blocked_ana(),
                no_checks(),
                everything_wrong,
                Err(PostSolutionError::ConsentNotCurrent),
            ),
            (
                blocked_ana(),
                no_checks(),
                consented,
                Err(PostSolutionError::Blocked),
            ),
            (
                site(),
                no_checks(),
                consented,
                Err(PostSolutionError::NoProblem { checked: None }),
            ),
            (
                site(),
                no_checks(),
                on_a_problem,
                refused_with(SolutionRefusal::NoUsableCheck),
            ),
            (
                site(),
                just_checked(),
                on_a_problem,
                refused_with(SolutionRefusal::Form {
                    repository: repository(),
                    error: Box::new(SolutionError::BlankName.into()),
                }),
            ),
        ] {
            let solutions = InMemorySolutions::default();

            assert_eq!(post(&members, &checks, &solutions, request), expected);
            assert_eq!(solutions.solutions(), [], "{expected:?}");
        }
    }

    #[test]
    fn only_the_members_own_check_of_the_last_hour_serves() {
        let ana = ana();
        let beto_checked = no_checks().with_public(beto().id(), &repository(), NOW);
        let found_nothing = no_checks().with_checks_at(ana.id(), [NOW]);
        for checks in [beto_checked, found_nothing, checked(Duration::hours(1))] {
            let solutions = InMemorySolutions::default();

            let posted = post(&site(), &checks, &solutions, request(&ana));

            assert_eq!(posted, refused_with(SolutionRefusal::NoUsableCheck));
            assert_eq!(solutions.solutions(), []);
        }
        let last_moment = checked(Duration::hours(1) - Duration::SECOND);
        let posted = post(
            &site(),
            &last_moment,
            &InMemorySolutions::default(),
            request(&ana),
        );
        assert!(posted.is_ok(), "{posted:?}");
    }

    /// The form is shown again only for a **Repository** a check still answers for.
    #[test]
    fn with_no_problem_chosen_or_one_nobody_sees_nothing_is_stored_and_the_usable_check_is_told() {
        let ana = ana();
        for (checks, checked) in [
            (just_checked(), Some(repository())),
            (checked(Duration::hours(1)), None),
            (no_checks(), None),
        ] {
            let solutions = InMemorySolutions::default();
            let on = |number| PostSolutionRequest {
                number,
                ..request(&ana)
            };

            let none = post(&site(), &checks, &solutions, on(None));
            let unknown = post(&site(), &checks, &solutions, on(Some(3)));

            assert_eq!(
                none,
                Err(PostSolutionError::NoProblemChosen {
                    checked: checked.clone()
                })
            );
            assert_eq!(unknown, Err(PostSolutionError::NoProblem { checked }));
            assert_eq!(solutions.solutions(), []);
        }
    }

    #[test]
    fn a_form_whose_repository_is_no_address_has_no_check() {
        let ana = ana();
        let typed = PostSolutionRequest {
            repository: "",
            ..request(&ana)
        };

        let posted = post(
            &site(),
            &just_checked(),
            &InMemorySolutions::default(),
            typed,
        );

        assert_eq!(posted, refused_with(SolutionRefusal::NoUsableCheck));
    }

    #[test]
    fn a_repeat_within_10_minutes_is_a_success_and_stores_nothing_more() {
        let ana = ana();
        let moments_ago = NOW - (Duration::minutes(10) - Duration::SECOND);
        let solutions = InMemorySolutions::default().with_solution(solution(&ana, moments_ago), 1);

        // The second check lapsed between the two posts.
        for checks in [just_checked(), checked(Duration::minutes(69))] {
            assert_eq!(post(&site(), &checks, &solutions, request(&ana)), repeat());
        }

        assert_eq!(solutions.solutions().len(), 1);
    }

    #[test]
    fn a_repository_that_is_a_solution_already_is_not_posted_again() {
        let ana = ana();
        let long_ago = NOW - Duration::minutes(10);
        let already_addresses = || refused_with(SolutionRefusal::AlreadyAddresses(posted_as_1()));
        let on_the_site = |posted_by: &Member, posted_at, problem| {
            InMemorySolutions::default().with_solution(solution(posted_by, posted_at), problem)
        };
        for (solutions, expected) in [
            (on_the_site(&ana, long_ago, 1), already_addresses()),
            (on_the_site(&beto(), NOW, 1), already_addresses()),
            (
                on_the_site(&ana, NOW, 2),
                refused_with(SolutionRefusal::AlreadyASolution {
                    solution: Box::new(posted_as_1()),
                    repository: repository(),
                }),
            ),
            (
                on_the_site(&ana, NOW, 1).all_hidden(),
                refused_with(SolutionRefusal::Hidden),
            ),
        ] {
            assert_eq!(
                post(&site(), &just_checked(), &solutions, request(&ana)),
                expected
            );
            assert_eq!(solutions.solutions().len(), 1);
        }
    }

    #[test]
    fn what_changes_on_the_site_while_it_is_posted_answers_as_if_it_had_been_so_before() {
        let ana = ana();
        let stored = |posted_by: &Member| {
            SolutionPosting::AlreadyASolution(ExistingSolution {
                solution: posted_as_1(),
                hidden: false,
                statement: Some(AddressStatement {
                    said_by: Some(posted_by.id()),
                    said_at: NOW,
                }),
            })
        };
        for (meanwhile, expected) in [
            (
                SolutionPosting::NoProblem,
                Err(PostSolutionError::NoProblem {
                    checked: Some(repository()),
                }),
            ),
            (SolutionPosting::NoMember, Err(PostSolutionError::NoMember)),
            (stored(&ana), repeat()),
            (
                stored(&beto()),
                refused_with(SolutionRefusal::AlreadyAddresses(posted_as_1())),
            ),
        ] {
            let solutions = InMemorySolutions::default().meanwhile(meanwhile);

            assert_eq!(
                post(&site(), &just_checked(), &solutions, request(&ana)),
                expected
            );
            assert_eq!(solutions.solutions(), []);
        }
    }

    /// What becomes of Ana's post at `now`, when **Solutions** since **Removed** were posted at
    /// each moment of `by_ana` and, by another **Member**, of `by_beto`.
    fn post_after(
        by_ana: &[OffsetDateTime],
        by_beto: &[OffsetDateTime],
        operator: &InMemoryOperator,
        now: OffsetDateTime,
    ) -> Result<SolutionPosted, PostSolutionError> {
        let ana = ana();
        let checks = no_checks().with_public(ana.id(), &repository(), now);
        let solutions = InMemorySolutions::default()
            .with_removed_at(ana.id(), by_ana.iter().copied())
            .with_removed_at(beto().id(), by_beto.iter().copied());

        let posted = post_telling(&site(), &checks, &solutions, operator, request(&ana), now);

        // All or nothing: a refused post leaves no Solution.
        assert_eq!(solutions.solutions().len(), usize::from(posted.is_ok()));
        posted
    }

    /// `count` moments before `now`, `apart` from each other, the latest `apart` ago.
    fn before(now: OffsetDateTime, count: i32, apart: Duration) -> Vec<OffsetDateTime> {
        (1..=count).map(|n| now - apart * n).collect()
    }

    /// A moment past Ana's first day, which started at [`NOW`].
    fn settled() -> OffsetDateTime {
        NOW + Duration::days(30)
    }

    #[test]
    fn the_last_solution_each_of_a_members_caps_allows_is_posted_and_the_next_refused() {
        let first_day = NOW + Duration::hours(6);
        for (now, last_allowed, first_refused, reached) in [
            (
                settled(),
                vec![settled() - Duration::minutes(1)],
                vec![settled() - Duration::seconds(59)],
                CapReached::PerMinute(Wait::Minutes(1)),
            ),
            (
                settled(),
                before(settled(), 4, Duration::HOUR),
                before(settled(), 5, Duration::HOUR),
                CapReached::PerDay(Wait::Hours(19)),
            ),
            // The first day ends in 18 hours, before the oldest leaves the day in 22.
            (
                first_day,
                before(first_day, 1, Duration::HOUR),
                before(first_day, 2, Duration::HOUR),
                CapReached::FirstDay(Wait::Hours(18)),
            ),
        ] {
            let operator = InMemoryOperator::default();

            let allowed = post_after(&last_allowed, &[], &operator, now);
            let refused = post_after(&first_refused, &[], &operator, now);

            assert!(allowed.is_ok(), "{reached:?}: {allowed:?}");
            assert_eq!(refused, refused_with(SolutionRefusal::CapReached(reached)));
            assert_eq!(operator.told(), [], "{reached:?}");
        }
    }

    #[test]
    fn the_solution_that_fills_a_site_wide_cap_is_posted_the_operator_told_and_the_next_refused() {
        let now = settled();
        for (limit, window, ago, wait) in [
            (
                60,
                Duration::hours(1),
                Duration::minutes(20),
                Wait::Minutes(40),
            ),
            (200, Duration::days(1), Duration::hours(3), Wait::Hours(21)),
        ] {
            let operator = InMemoryOperator::default();
            let mut by_beto = vec![now - ago; limit - 1];

            let filling = post_after(&[], &by_beto, &operator, now);
            by_beto.push(now - ago);
            let next = post_after(&[], &by_beto, &operator, now);

            let Ok(SolutionPosted::Stored {
                solution: NamedSolution { number, .. },
                fills_site_cap: Some(cap),
                ..
            }) = filling
            else {
                panic!("the last one was not stored filling the cap: {filling:?}");
            };
            assert_eq!(usize::try_from(cap.limit()), Ok(limit));
            assert_eq!(cap.window(), window);
            assert_eq!(
                operator.told(),
                [OperatorEmail::PostingCapFilled {
                    kind: PostKind::Solution,
                    number,
                    cap,
                }]
            );
            let closed = CapReached::SiteWide(wait);
            assert_eq!(next, refused_with(SolutionRefusal::CapReached(closed)));
        }
    }

    /// How many **Solutions**, **Tags** and creations of Tags `solutions` holds.
    fn stored(solutions: &InMemorySolutions) -> (usize, usize, usize) {
        (
            solutions.solutions().len(),
            solutions.tags().len(),
            solutions.tag_creations().len(),
        )
    }

    #[test]
    fn a_broken_rule_of_the_categories_or_the_tags_refuses_the_post_and_stores_nothing() {
        let ana = ana();
        let sound = request(&ana);
        let filed = |categories| PostSolutionRequest {
            categories,
            ..sound
        };
        let tagged = |tags| PostSolutionRequest { tags, ..sound };
        for (typed, error) in [
            (filed(&[]), CategoryError::NoneChosen.into()),
            (filed(&["no-existe"]), CategoryError::NoneChosen.into()),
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
                tagged("a1, #mal"),
                SolutionFormError::Tags(TagError::OutOfShape {
                    tag: "#mal".to_owned(),
                }),
            ),
            (
                tagged("a1, Grosería"),
                SolutionFormError::Tags(TagError::Unavailable {
                    tag: "grosería".to_owned(),
                }),
            ),
        ] {
            let solutions = InMemorySolutions::default();

            let posted = post(&site(), &just_checked(), &solutions, typed);

            let repository = repository();
            assert_eq!(
                posted,
                refused_with(SolutionRefusal::Form {
                    repository,
                    error: Box::new(error),
                })
            );
            assert_eq!(stored(&solutions), (0, 0, 0));
        }
    }

    #[test]
    fn three_categories_otro_alone_and_six_tags_are_accepted_and_a_merged_tag_is_followed() {
        let ana = ana();
        for (categories, tags, filed, carried) in [
            (
                &["salud", "movilidad", "basura"][..],
                "a1,a2,a3,a4,a5,a6",
                &["movilidad", "basura", "salud"][..],
                &["a1", "a2", "a3", "a4", "a5", "a6"][..],
            ),
            (&["otro"], "Botica, FARMACIAS", &["otro"], &["farmacias"]),
            (&["otro"], " , ", &["otro"], &[]),
        ] {
            let solutions = InMemorySolutions::default();
            let typed = PostSolutionRequest {
                categories,
                tags,
                ..request(&ana)
            };

            let posted = post(&site(), &just_checked(), &solutions, typed);

            assert!(posted.is_ok(), "{posted:?}");
            let content = solutions.solutions()[0].0.content.clone();
            assert_eq!(content.categories.slugs(), filed);
            let folded: Vec<_> = content.tags.as_slice().iter().map(Tag::folded).collect();
            assert_eq!(folded, carried);
        }
    }

    #[test]
    fn new_tags_past_the_cap_refuse_the_post_and_ones_that_exist_are_free() {
        let ana = ana();
        let at_the_cap =
            || InMemorySolutions::default().with_tags_created(ana.id(), [NOW - Duration::HOUR; 19]);
        let one_new = at_the_cap().with_tag("turnos");

        let refused = post(&site(), &just_checked(), &at_the_cap(), request(&ana));
        let allowed = post(&site(), &just_checked(), &one_new, request(&ana));

        let Err(PostSolutionError::Refused {
            refusal: SolutionRefusal::TagCapReached { reached, .. },
            ..
        }) = refused
        else {
            panic!("the cap on new Tags did not refuse it: {refused:?}");
        };
        assert_eq!(reached.hours(), 23);
        assert!(allowed.is_ok(), "{allowed:?}");
        assert_eq!(one_new.tag_creations().len(), 20);
    }

    #[test]
    fn a_failed_email_to_the_operator_leaves_the_solution_posted() {
        let operator = InMemoryOperator::default();
        operator.fail();

        let posted = post_after(
            &[],
            &[settled() - Duration::MINUTE; 59],
            &operator,
            settled(),
        );

        assert!(posted.is_ok(), "{posted:?}");
    }

    #[test]
    fn a_reached_cap_answers_after_what_is_on_the_site_already_and_the_rules_of_the_text() {
        let ana = ana();
        let at_the_cap = |solutions: InMemorySolutions| {
            solutions.with_removed_at(ana.id(), before(NOW, 2, Duration::HOUR))
        };
        let empty = InMemorySolutions::default;
        let blank = PostSolutionRequest {
            name: " ",
            ..request(&ana)
        };

        let repeated = post(
            &site(),
            &just_checked(),
            &at_the_cap(empty().with_solution(solution(&ana, NOW), 1)),
            request(&ana),
        );
        let refused = post(&site(), &just_checked(), &at_the_cap(empty()), blank);

        assert_eq!(repeated, repeat());
        assert_eq!(
            refused,
            refused_with(SolutionRefusal::Form {
                repository: repository(),
                error: Box::new(SolutionError::BlankName.into()),
            })
        );
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let solutions = InMemorySolutions::default();
        solutions.fail();

        let posted = post(&site(), &just_checked(), &solutions, request(&ana));

        assert_eq!(posted, Err(PostSolutionError::Repository(RepositoryError)));
    }
}
