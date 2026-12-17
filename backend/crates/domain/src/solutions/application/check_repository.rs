use time::OffsetDateTime;
use uuid::Uuid;

use super::caps::{one_more_post_fits, one_more_statement_fits};
use super::ports::{
    CheckBeginning, HostAnswer, NewRepositoryCheck, ProposalProblem, PublicRepository,
    RepositoryCheckRepository, RepositoryHosts, SolutionRepository,
};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::{CapReached, Wait};
use crate::solutions::{InvalidRepositoryAddress, REPOSITORY_CHECK_CAPS, RepositoryAddress};

/// A **Member** giving the address of a **Repository** on the page of a **Problem**, the first
/// step of proposing a **Solution** for it.
#[derive(Debug, Clone, Copy)]
pub struct CheckRequest<'a> {
    /// The **Member** who proposes, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The id the check gets if its host is asked.
    pub id: Uuid,
    /// The public number of the **Problem** (ADR 0018).
    pub number: i64,
    /// The address of the **Repository** as the **Member** typed it.
    pub repository: &'a str,
}

/// A public **Repository** the **Member** may go on to propose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedRepository {
    /// The **Problem** it is proposed for.
    pub problem: ProposalProblem,
    /// What its host answered, which is stored for the second step.
    pub repository: PublicRepository,
}

/// Why a **Repository** may not be proposed, when the **Member** and the **Problem** allow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CheckRefusal {
    /// What was typed is no address on one of the three hosts.
    #[error(transparent)]
    Address(#[from] InvalidRepositoryAddress),
    /// The **Member** used up their checks, and the wait until one more fits.
    #[error("the Member used up their checks of Repositories")]
    ChecksUsedUp(Wait),
    /// There is no public **Repository** at the address.
    #[error("there is no public Repository at the address")]
    NoPublicRepository,
    /// The host could not answer, or was not asked, as while its limit is spent.
    #[error("the host could not answer")]
    HostCouldNotAnswer,
    /// The **Repository** is a **Hidden** **Solution**, its poster told no more than anyone.
    #[error("the Repository is a Hidden Solution")]
    Hidden,
    /// The **Repository** is the **Solution** with this number, which already addresses the
    /// **Problem**.
    #[error("the Solution already addresses the Problem")]
    AlreadyAddresses(i64),
    /// The **Repository** is a **Solution** that does not address the **Problem** yet, and the
    /// **Member's** cap on saying that one does is reached (ADR 0019).
    #[error("the cap on statements is reached")]
    StatementCapReached(CapReached),
    /// The **Repository** would be a new **Solution**, and a cap on posting one, of the whole
    /// site or of the **Member**, is reached (ADR 0019).
    #[error("a posting cap is reached")]
    PostingCapReached(CapReached),
}

/// Why a check ended with no **Repository** to propose.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CheckRepositoryError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept
    /// again first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// No **Problem** anyone can see has the number, as when it is **Hidden**.
    #[error("no Problem anyone can see has the number")]
    NoProblem,
    /// The **Repository** may not be proposed for `problem`.
    #[error("the Repository may not be proposed")]
    Refused {
        /// The **Problem** it was proposed for.
        problem: ProposalProblem,
        /// Why not.
        #[source]
        refusal: CheckRefusal,
    },
    /// The **Member** left the site meanwhile.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Checks with its host, at `now`, that the **Repository** a **Member** gave the address of is
/// public, and keeps the answer for the second step of proposing it (spec #333, "Proposing,
/// step by step"; ADR 0025).
///
/// The checks run in this order, and the first that fails answers: the Member's consent is to
/// the Privacy notice in force; they may write, as [`may_write`] answers; a **Problem** anyone
/// can see has the number; the address is on one of the three hosts; the Member's checks are
/// not used up ([`REPOSITORY_CHECK_CAPS`]); and the host answers that the Repository is public.
///
/// Then what the Repository is on the site, by its host and the host's numeric id, so a renamed
/// one is recognised by either name. A **Hidden** **Solution** is refused, and so is one that
/// already addresses the Problem. One that does not leads to the second step unless the Member's
/// cap on statements is reached ([`ADDRESS_STATEMENT_CAPS`](crate::solutions::ADDRESS_STATEMENT_CAPS)),
/// and a Repository that is no Solution yet unless a cap on posting one is
/// ([`PostingCaps::POSTS`](crate::problems::PostingCaps::POSTS), counted apart from
/// **Problems**), so that the Member is told before they write or confirm anything.
///
/// The check is stored before its host is asked, so it counts whatever the host answers, and
/// even when nobody waits for the answer. One whose host was not asked after all, as while its
/// limit is spent, is deleted again, so it counts for nothing. A refusal before the check is stored
/// stores nothing, and one after the host is asked nothing more.
///
/// # Errors
///
/// [`CheckRepositoryError`], naming the first check that failed, or that the Member left the
/// site meanwhile, or that storage failed.
pub async fn check_repository<M, C, S, H>(
    members: &M,
    checks: &C,
    solutions: &S,
    hosts: &H,
    request: CheckRequest<'_>,
    now: OffsetDateTime,
) -> Result<CheckedRepository, CheckRepositoryError>
where
    M: MemberRepository,
    C: RepositoryCheckRepository,
    S: SolutionRepository,
    H: RepositoryHosts,
{
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(CheckRepositoryError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(CheckRepositoryError::Blocked);
    }
    let problem = checks
        .visible_problem(request.number)
        .await?
        .ok_or(CheckRepositoryError::NoProblem)?;
    let refused = |problem, refusal| Err(CheckRepositoryError::Refused { problem, refusal });
    let address = match RepositoryAddress::new(request.repository) {
        Ok(address) => address,
        Err(invalid) => return refused(problem, CheckRefusal::Address(invalid)),
    };
    let check = NewRepositoryCheck {
        id: request.id,
        member_id: member.id(),
        address,
        checked_at: now,
    };
    let caps = REPOSITORY_CHECK_CAPS.in_force(member.consented_at(), now);
    match checks.begin(&check, &caps).await? {
        CheckBeginning::Begun => {}
        CheckBeginning::CapReached(reached) => {
            return refused(problem, CheckRefusal::ChecksUsedUp(reached.wait()));
        }
        CheckBeginning::NoMember => return Err(CheckRepositoryError::NoMember),
    }
    let repository = match hosts.ask(&check.address).await {
        HostAnswer::Public(repository) => repository,
        HostAnswer::NoPublicRepository => {
            return refused(problem, CheckRefusal::NoPublicRepository);
        }
        HostAnswer::CouldNotAnswer => return refused(problem, CheckRefusal::HostCouldNotAnswer),
        HostAnswer::NotAsked => {
            checks.delete_check(check.id).await?;
            return refused(problem, CheckRefusal::HostCouldNotAnswer);
        }
    };
    if !checks.keep_answer(check.id, &repository).await? {
        return Err(CheckRepositoryError::NoMember);
    }
    let existing = solutions
        .with_repository(&repository, problem.number)
        .await?;
    // Each cap counts one of the two things the second step may store, so only the one that
    // would count this Repository may refuse it.
    let fits = match existing {
        Some(existing) if existing.hidden => return refused(problem, CheckRefusal::Hidden),
        Some(existing) if existing.statement.is_some() => {
            return refused(problem, CheckRefusal::AlreadyAddresses(existing.number));
        }
        Some(_) => one_more_statement_fits(solutions, member, now)
            .await?
            .map_err(CheckRefusal::StatementCapReached),
        None => one_more_post_fits(solutions, member, now)
            .await?
            .map_err(CheckRefusal::PostingCapReached),
    };
    if let Err(refusal) = fits {
        return refused(problem, refusal);
    }
    Ok(CheckedRepository {
        problem,
        repository,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::cell::Cell;

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{
        FakeHosts, InMemoryChecks, InMemorySolutions, StoredCheck, a_solution_by,
    };
    use super::super::ports::NewSolution;
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::reports::ReportReason;
    use crate::solutions::RepositoryHost;

    /// The version of the **Privacy notice** the fake **Members** consented to.
    const IN_FORCE: u32 = 1;
    const TYPED: &str = "https://github.com/ana/mapa";
    const CHECK_ID: Uuid = Uuid::from_u128(7);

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

    /// The one **Problem** anyone can see, numbered 1.
    fn the_problem() -> ProposalProblem {
        ProposalProblem {
            number: 1,
            title: "No pharmacy opens at night".to_owned(),
        }
    }

    fn with_the_problem() -> InMemoryChecks {
        InMemoryChecks::default().with_problem(1, &the_problem().title)
    }

    fn public_repository() -> PublicRepository {
        PublicRepository {
            host: RepositoryHost::GitHub,
            host_repository_id: 42,
            path: "Ana/mapa".to_owned(),
            licence: Some("MIT".to_owned()),
        }
    }

    fn public() -> FakeHosts {
        FakeHosts::answering(HostAnswer::Public(public_repository()))
    }

    /// Ana giving `repository` on the page of the **Problem** numbered `number`.
    fn request<'a>(ana: &'a Member, number: i64, repository: &'a str) -> CheckRequest<'a> {
        CheckRequest {
            member: ana,
            consent_version: IN_FORCE,
            id: CHECK_ID,
            number,
            repository,
        }
    }

    fn check(
        members: &InMemoryMembers,
        checks: &InMemoryChecks,
        hosts: &FakeHosts,
        request: CheckRequest<'_>,
    ) -> Result<CheckedRepository, CheckRepositoryError> {
        let solutions = InMemorySolutions::default();
        check_beside(members, checks, &solutions, hosts, request)
    }

    /// The same, beside the **Solutions** already on the site.
    fn check_beside(
        members: &InMemoryMembers,
        checks: &InMemoryChecks,
        solutions: &InMemorySolutions,
        hosts: &FakeHosts,
        request: CheckRequest<'_>,
    ) -> Result<CheckedRepository, CheckRepositoryError> {
        block_on(check_repository(
            members, checks, solutions, hosts, request, NOW,
        ))
    }

    fn refused(refusal: CheckRefusal) -> Result<CheckedRepository, CheckRepositoryError> {
        Err(CheckRepositoryError::Refused {
            problem: the_problem(),
            refusal,
        })
    }

    /// `count` moments ago, one a minute, the latest a minute before [`NOW`].
    fn by_the_minute(count: i64) -> impl Iterator<Item = OffsetDateTime> {
        (1..=count).map(|minutes| NOW - Duration::minutes(minutes))
    }

    #[test]
    fn a_public_repository_is_answered_and_kept_for_the_member_who_asked() {
        let ana = ana();
        let (checks, hosts) = (with_the_problem(), public());

        let checked = check(&site(), &checks, &hosts, request(&ana, 1, TYPED));

        assert_eq!(
            checked,
            Ok(CheckedRepository {
                problem: the_problem(),
                repository: public_repository(),
            })
        );
        assert_eq!(
            checks.checks(),
            [StoredCheck {
                id: CHECK_ID,
                member_id: ana.id(),
                checked_at: NOW,
                answer: Some(public_repository()),
            }]
        );
        assert_eq!(hosts.asked(), ["ana/mapa"]);
    }

    #[test]
    fn a_check_the_host_finds_nothing_for_or_cannot_answer_is_kept_with_no_answer() {
        for (answer, refusal) in [
            (
                HostAnswer::NoPublicRepository,
                CheckRefusal::NoPublicRepository,
            ),
            (HostAnswer::CouldNotAnswer, CheckRefusal::HostCouldNotAnswer),
        ] {
            let ana = ana();
            let (checks, hosts) = (with_the_problem(), FakeHosts::answering(answer));

            let checked = check(&site(), &checks, &hosts, request(&ana, 1, TYPED));

            assert_eq!(checked, refused(refusal));
            let answers: Vec<_> = checks.checks().into_iter().map(|c| c.answer).collect();
            assert_eq!(answers, [None]);
        }
    }

    #[test]
    fn a_check_whose_host_was_not_asked_is_refused_alike_and_leaves_the_members_count_as_it_was() {
        let ana = ana();
        let hosts = FakeHosts::answering(HostAnswer::NotAsked);
        let checks = with_the_problem().with_checks_at(ana.id(), by_the_minute(19));
        let before = checks.checks();

        for _ in 0..2 {
            let checked = check(&site(), &checks, &hosts, request(&ana, 1, TYPED));

            assert_eq!(checked, refused(CheckRefusal::HostCouldNotAnswer));
            assert_eq!(checks.checks(), before);
        }
        assert_eq!(hosts.asked(), [""; 0]);

        // The place is still there for a host that may be asked.
        let twentieth = check(&site(), &checks, &public(), request(&ana, 1, TYPED));
        assert!(twentieth.is_ok(), "{twentieth:?}");
    }

    /// A host that sees how many checks are stored at the moment it is asked.
    struct Onlooker<'a> {
        checks: &'a InMemoryChecks,
        stored_when_asked: Cell<Option<usize>>,
    }

    impl RepositoryHosts for Onlooker<'_> {
        async fn ask(&self, _: &RepositoryAddress) -> HostAnswer {
            self.stored_when_asked.set(Some(self.checks.checks().len()));
            HostAnswer::CouldNotAnswer
        }
    }

    #[test]
    fn a_check_is_stored_before_its_host_is_asked() {
        let ana = ana();
        let checks = with_the_problem();
        let host = Onlooker {
            checks: &checks,
            stored_when_asked: Cell::new(None),
        };

        let checked = block_on(check_repository(
            &site(),
            &checks,
            &InMemorySolutions::default(),
            &host,
            request(&ana, 1, TYPED),
            NOW,
        ));

        assert_eq!(checked, refused(CheckRefusal::HostCouldNotAnswer));
        assert_eq!(host.stored_when_asked.get(), Some(1));
    }

    /// Everything is wrong at first, and each step puts right what the one before was refused
    /// for, so each refusal wins over all that come after it.
    #[test]
    fn the_first_check_that_fails_answers_and_no_host_is_asked_before_the_last() {
        let ana = ana();
        let hosts = FakeHosts::answering(HostAnswer::NoPublicRepository);
        let used_up = || with_the_problem().with_checks_at(ana.id(), by_the_minute(20));
        let everything_wrong = CheckRequest {
            consent_version: IN_FORCE + 1,
            ..request(&ana, 2, "ssh://git@github.com/ana/mapa")
        };
        let consented = CheckRequest {
            consent_version: IN_FORCE,
            ..everything_wrong
        };
        let on_a_problem = CheckRequest {
            number: 1,
            ..consented
        };
        let with_an_address = CheckRequest {
            repository: TYPED,
            ..on_a_problem
        };

        for (members, request, expected) in [
            (
                blocked_ana(),
                everything_wrong,
                Err(CheckRepositoryError::ConsentNotCurrent),
            ),
            (blocked_ana(), consented, Err(CheckRepositoryError::Blocked)),
            (site(), consented, Err(CheckRepositoryError::NoProblem)),
            (
                site(),
                on_a_problem,
                refused(CheckRefusal::Address(InvalidRepositoryAddress)),
            ),
            // The oldest of the 20 was asked for 20 minutes ago.
            (
                site(),
                with_an_address,
                refused(CheckRefusal::ChecksUsedUp(Wait::Hours(24))),
            ),
        ] {
            let checks = used_up();

            assert_eq!(check(&members, &checks, &hosts, request), expected);
            assert_eq!(hosts.asked(), [""; 0], "{expected:?}");
            assert_eq!(checks.checks().len(), 20, "{expected:?}");
        }
        assert_eq!(
            check(&site(), &with_the_problem(), &hosts, with_an_address),
            refused(CheckRefusal::NoPublicRepository)
        );
    }

    #[test]
    fn the_twentieth_check_of_a_day_is_allowed_and_the_next_waits_for_the_oldest_to_leave_it() {
        let ana = ana();
        let hosts = public();
        let oldest = NOW - Duration::hours(20);
        let checks = with_the_problem()
            .with_checks_at(ana.id(), [NOW - Duration::hours(24), oldest])
            .with_checks_at(ana.id(), by_the_minute(18));

        let twentieth = check(&site(), &checks, &hosts, request(&ana, 1, TYPED));
        let next = check(&site(), &checks, &hosts, request(&ana, 1, TYPED));

        assert!(twentieth.is_ok(), "{twentieth:?}");
        assert_eq!(next, refused(CheckRefusal::ChecksUsedUp(Wait::Hours(4))));
        assert_eq!(hosts.asked().len(), 1);
    }

    /// Ana, on her first day, posted two **Solutions** today.
    fn no_more_posts_for_ana() -> InMemorySolutions {
        InMemorySolutions::default().with_removed_at(
            ana().id(),
            [NOW - Duration::hours(1), NOW - Duration::hours(2)],
        )
    }

    #[test]
    fn a_new_repository_is_refused_at_a_posting_cap_with_its_wait_and_only_the_check_is_kept() {
        let ana = ana();
        let full = InMemorySolutions::default()
            .with_removed_at(beto().id(), [NOW - Duration::minutes(30); 60]);
        for (solutions, reached) in [
            // The older leaves the day in 22 hours, before the first day ends in 24.
            (
                no_more_posts_for_ana(),
                CapReached::FirstDay(Wait::Hours(22)),
            ),
            (full, CapReached::SiteWide(Wait::Minutes(30))),
        ] {
            let checks = with_the_problem();

            let checked = check_beside(
                &site(),
                &checks,
                &solutions,
                &public(),
                request(&ana, 1, TYPED),
            );

            assert_eq!(checked, refused(CheckRefusal::PostingCapReached(reached)));
            assert_eq!(checks.checks().len(), 1);
            assert_eq!(solutions.solutions(), []);
        }
    }

    /// Beto's **Solution** of [`public_repository`], which addresses the **Problem** numbered
    /// `problem`, renamed since it was posted.
    fn betos_solution(problem: i64) -> (NewSolution, i64) {
        let mut solution = a_solution_by(beto().id(), NOW - Duration::days(2));
        solution.repository.path = "ana/otro-nombre".to_owned();
        (solution, problem)
    }

    #[test]
    fn a_repository_that_is_a_solution_is_refused_when_it_addresses_the_problem_or_is_hidden() {
        let ana = ana();
        let kept = |problem| {
            let (solution, problem) = betos_solution(problem);
            InMemorySolutions::default()
                .with_solution(solution, problem)
                .with_logged_at(ana.id(), [NOW])
        };
        for (solutions, refusal) in [
            (kept(1), CheckRefusal::AlreadyAddresses(1)),
            (kept(1).all_hidden(), CheckRefusal::Hidden),
            (kept(2).all_hidden(), CheckRefusal::Hidden),
            (
                kept(2),
                CheckRefusal::StatementCapReached(CapReached::PerMinute(Wait::Minutes(1))),
            ),
        ] {
            let before = solutions.statements();

            let checked = check_beside(
                &site(),
                &with_the_problem(),
                &solutions,
                &public(),
                request(&ana, 1, TYPED),
            );

            assert_eq!(checked, refused(refusal));
            assert_eq!(solutions.statements(), before);
            assert_eq!(solutions.logged().len(), 1);
        }
    }

    #[test]
    fn a_solution_of_another_problem_meets_no_posting_cap() {
        let ana = ana();
        let (existing, problem) = betos_solution(2);
        let solutions = no_more_posts_for_ana().with_solution(existing, problem);

        let checked = check_beside(
            &site(),
            &with_the_problem(),
            &solutions,
            &public(),
            request(&ana, 1, TYPED),
        );

        assert!(checked.is_ok(), "{checked:?}");
    }

    #[test]
    fn another_members_checks_use_up_none_of_this_members() {
        let ana = ana();
        let beto = beto().id();
        let checks = with_the_problem().with_checks_at(beto, by_the_minute(20));

        let checked = check(&site(), &checks, &public(), request(&ana, 1, TYPED));

        assert!(checked.is_ok(), "{checked:?}");
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_has_no_host_asked() {
        let ana = ana();
        let (checks, hosts) = (with_the_problem().without_member(ana.id()), public());

        let checked = check(&site(), &checks, &hosts, request(&ana, 1, TYPED));

        assert_eq!(checked, Err(CheckRepositoryError::NoMember));
        assert_eq!(hosts.asked(), [""; 0]);
    }

    #[test]
    fn a_member_who_leaves_the_site_while_the_host_answers_has_nothing_kept() {
        let ana = ana();
        let checks = with_the_problem();
        checks.let_the_member_leave_meanwhile();

        let checked = check(&site(), &checks, &public(), request(&ana, 1, TYPED));

        assert_eq!(checked, Err(CheckRepositoryError::NoMember));
        assert_eq!(checks.checks(), []);
    }

    #[test]
    fn a_repository_that_fails_is_an_error_and_no_host_is_asked() {
        let ana = ana();
        let (checks, hosts) = (with_the_problem(), public());
        checks.fail();

        let checked = check(&site(), &checks, &hosts, request(&ana, 1, TYPED));

        assert_eq!(
            checked,
            Err(CheckRepositoryError::Repository(RepositoryError))
        );
        assert_eq!(hosts.asked(), [""; 0]);
    }
}
