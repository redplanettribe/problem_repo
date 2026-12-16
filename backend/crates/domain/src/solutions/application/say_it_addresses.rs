use time::OffsetDateTime;

use super::ports::{
    Addressing, NewAddressStatement, ProposalProblem, RepositoryCheckRepository, SolutionRepository,
};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::CapReached;
use crate::solutions::ADDRESS_STATEMENT_CAPS;

/// A **Member** saying that a **Solution** already on the site addresses a **Problem**, the second
/// step of proposing a **Repository** that is one.
#[derive(Debug, Clone, Copy)]
pub struct SayItAddressesRequest<'a> {
    /// The **Member** who says it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The public number of the **Problem** (ADR 0018).
    pub number: i64,
    /// The public number of the **Solution**.
    pub solution: i64,
}

/// What became of a statement that was not refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatementMade {
    /// It was stored, about this **Problem**.
    Stored(ProposalProblem),
    /// The **Member** said the same of this **Problem** within the
    /// [`REPEAT_WINDOW`](crate::problems::application::REPEAT_WINDOW); nothing was stored.
    Repeat(ProposalProblem),
}

/// Why a statement was not stored, when the **Member** and the **Problem** allow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StatementRefusal {
    /// No **Solution** anyone can see has the number, as when it is **Hidden**, its poster told
    /// no more than anyone.
    #[error("no Solution anyone can see has the number")]
    NoSolution,
    /// The **Solution**, by its number, already addresses the **Problem**.
    #[error("the Solution already addresses the Problem")]
    AlreadyAddresses(i64),
    /// The **Member's** cap on statements is reached (ADR 0019).
    #[error("the cap on statements is reached")]
    CapReached(CapReached),
}

/// Why a statement was not stored. Nothing was.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SayItAddressesError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept
    /// again first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// No **Problem** anyone can see has the number, as when it became **Hidden** or **Removed**
    /// between the two steps.
    #[error("no Problem anyone can see has the number")]
    NoProblem,
    /// It may not be said of `problem`.
    #[error("the statement is refused")]
    Refused {
        /// The **Problem** it is about.
        problem: ProposalProblem,
        /// Why not.
        #[source]
        refusal: StatementRefusal,
    },
    /// The **Member** left the site meanwhile.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Stores, at `now`, a **Member's** statement that a **Solution** addresses a **Problem** (spec
/// #333, "Who may say a Solution addresses a Problem, and undo it"). Any Member who may write may
/// say it, of any Problem and Solution anyone can see, whoever posted either.
///
/// The checks run in this order, and the first that fails answers: the Member's consent is to
/// the Privacy notice in force; they may write, as [`may_write`] answers; anyone can see the
/// Problem, then the Solution; nobody said it yet; and the Member's cap on statements is not
/// reached ([`ADDRESS_STATEMENT_CAPS`]). The cap counts a log and not the statements, so one
/// withdrawn since still counts, and one made by posting a Solution never does.
///
/// The same Member saying the same within 10 minutes is [`StatementMade::Repeat`].
///
/// # Errors
///
/// [`SayItAddressesError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn say_it_addresses<M, C, S>(
    members: &M,
    checks: &C,
    solutions: &S,
    request: SayItAddressesRequest<'_>,
    now: OffsetDateTime,
) -> Result<StatementMade, SayItAddressesError>
where
    M: MemberRepository,
    C: RepositoryCheckRepository,
    S: SolutionRepository,
{
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(SayItAddressesError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(SayItAddressesError::Blocked);
    }
    let problem = checks
        .visible_problem(request.number)
        .await?
        .ok_or(SayItAddressesError::NoProblem)?;
    let statement = NewAddressStatement {
        solution: request.solution,
        problem: problem.number,
        said_by: member.id(),
        said_at: now,
    };
    let caps = ADDRESS_STATEMENT_CAPS.in_force(member.consented_at(), now);
    let refusal = match solutions.say_it_addresses(&statement, &caps).await? {
        Addressing::Said => return Ok(StatementMade::Stored(problem)),
        Addressing::AlreadySaid(said) if said.is_repeated_by(member.id(), now) => {
            return Ok(StatementMade::Repeat(problem));
        }
        Addressing::AlreadySaid(_) => StatementRefusal::AlreadyAddresses(request.solution),
        Addressing::CapReached(reached) => StatementRefusal::CapReached(reached),
        Addressing::NoSolution => StatementRefusal::NoSolution,
        Addressing::NoProblem => return Err(SayItAddressesError::NoProblem),
        Addressing::NoMember => return Err(SayItAddressesError::NoMember),
    };
    Err(SayItAddressesError::Refused { problem, refusal })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryChecks, InMemorySolutions, a_solution_by};
    use super::super::ports::AddressStatement;
    use super::super::withdraw_statement::{WithdrawStatementRequest, withdraw_statement};
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::problems::Wait;
    use crate::reports::ReportReason;

    /// The version of the **Privacy notice** the fake **Members** consented to.
    const IN_FORCE: u32 = 1;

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

    fn problems() -> InMemoryChecks {
        InMemoryChecks::default().with_problem(1, &the_problem().title)
    }

    /// Beto's **Solution**, posted long ago for the **Problem** numbered 2.
    fn betos_solution() -> InMemorySolutions {
        let long_ago = NOW - Duration::days(9);
        InMemorySolutions::default().with_solution(a_solution_by(beto().id(), long_ago), 2)
    }

    /// Ana saying that the **Solution** numbered 1 addresses the **Problem** numbered 1.
    fn request(ana: &Member) -> SayItAddressesRequest<'_> {
        SayItAddressesRequest {
            member: ana,
            consent_version: IN_FORCE,
            number: 1,
            solution: 1,
        }
    }

    fn say_at(
        members: &InMemoryMembers,
        solutions: &InMemorySolutions,
        request: SayItAddressesRequest<'_>,
        now: OffsetDateTime,
    ) -> Result<StatementMade, SayItAddressesError> {
        block_on(say_it_addresses(
            members,
            &problems(),
            solutions,
            request,
            now,
        ))
    }

    fn say(
        solutions: &InMemorySolutions,
        request: SayItAddressesRequest<'_>,
    ) -> Result<StatementMade, SayItAddressesError> {
        say_at(&site(), solutions, request, NOW)
    }

    fn refused(refusal: StatementRefusal) -> Result<StatementMade, SayItAddressesError> {
        Err(SayItAddressesError::Refused {
            problem: the_problem(),
            refusal,
        })
    }

    #[test]
    fn it_is_stored_with_who_and_when_and_logged_for_the_cap() {
        let ana = ana();
        let solutions = betos_solution();

        let said = say(&solutions, request(&ana));

        assert_eq!(said, Ok(StatementMade::Stored(the_problem())));
        assert_eq!(
            solutions.statements().last(),
            Some(&(
                1,
                AddressStatement {
                    said_by: Some(ana.id()),
                    said_at: NOW,
                }
            ))
        );
        assert_eq!(solutions.logged(), [(ana.id(), NOW)]);
    }

    /// Everything is wrong at first, and each step puts right what the one before was refused
    /// for, so each refusal wins over all that come after it.
    #[test]
    fn the_first_check_that_fails_answers_and_nothing_is_stored() {
        let ana = ana();
        let everything_wrong = SayItAddressesRequest {
            consent_version: IN_FORCE + 1,
            number: 2,
            solution: 2,
            ..request(&ana)
        };
        let consented = SayItAddressesRequest {
            consent_version: IN_FORCE,
            ..everything_wrong
        };
        let on_a_problem = SayItAddressesRequest {
            number: 1,
            ..consented
        };
        let used_up = || betos_solution().with_logged_at(ana.id(), [NOW]);
        let already = || used_up().with_statement(1, Some(beto().id()), NOW);
        let cap = StatementRefusal::CapReached(CapReached::PerMinute(Wait::Minutes(1)));

        for (members, solutions, request, expected) in [
            (
                blocked_ana(),
                already(),
                everything_wrong,
                Err(SayItAddressesError::ConsentNotCurrent),
            ),
            (
                blocked_ana(),
                already(),
                consented,
                Err(SayItAddressesError::Blocked),
            ),
            (
                site(),
                already(),
                consented,
                Err(SayItAddressesError::NoProblem),
            ),
            (
                site(),
                already(),
                on_a_problem,
                refused(StatementRefusal::NoSolution),
            ),
            (
                site(),
                already().all_hidden(),
                request(&ana),
                refused(StatementRefusal::NoSolution),
            ),
            (
                site(),
                already(),
                request(&ana),
                refused(StatementRefusal::AlreadyAddresses(1)),
            ),
            (site(), used_up(), request(&ana), refused(cap)),
        ] {
            let before = solutions.statements();

            assert_eq!(say_at(&members, &solutions, request, NOW), expected);
            assert_eq!(solutions.statements(), before, "{expected:?}");
            assert_eq!(solutions.logged().len(), 1, "{expected:?}");
        }
    }

    #[test]
    fn a_repeat_within_10_minutes_is_a_success_even_at_the_cap_and_later_it_is_refused() {
        let ana = ana();
        let solutions = betos_solution();
        say(&solutions, request(&ana)).unwrap();

        let just_after = NOW + Duration::minutes(10) - Duration::SECOND;
        for now in [NOW, just_after] {
            let repeat = say_at(&site(), &solutions, request(&ana), now);
            assert_eq!(repeat, Ok(StatementMade::Repeat(the_problem())));
        }
        let later = say_at(
            &site(),
            &solutions,
            request(&ana),
            NOW + Duration::minutes(10),
        );

        assert_eq!(later, refused(StatementRefusal::AlreadyAddresses(1)));
        assert_eq!(solutions.statements().len(), 2);
        assert_eq!(solutions.logged().len(), 1);
    }

    #[test]
    fn the_last_statement_each_cap_allows_is_stored_and_the_next_refused() {
        let ana = ana();
        // Ana's first day starts at NOW.
        let first_day = NOW + Duration::hours(12);
        let settled = NOW + Duration::days(30);
        let hourly = |now: OffsetDateTime, count: i32| -> Vec<_> {
            (1..=count).map(|n| now - Duration::HOUR * n).collect()
        };
        for (now, last_allowed, first_refused, reached) in [
            (
                settled,
                vec![settled - Duration::MINUTE],
                vec![settled - Duration::seconds(59)],
                CapReached::PerMinute(Wait::Minutes(1)),
            ),
            (
                settled,
                hourly(settled, 9),
                hourly(settled, 10),
                CapReached::PerDay(Wait::Hours(14)),
            ),
            // The first day ends in 12 hours, before the oldest leaves the day in 19.
            (
                first_day,
                hourly(first_day, 4),
                hourly(first_day, 5),
                CapReached::FirstDay(Wait::Hours(12)),
            ),
        ] {
            let after = |logged| {
                let solutions = betos_solution().with_logged_at(ana.id(), logged);
                say_at(&site(), &solutions, request(&ana), now)
            };

            assert_eq!(
                after(last_allowed),
                Ok(StatementMade::Stored(the_problem())),
                "{reached:?}"
            );
            assert_eq!(
                after(first_refused),
                refused(StatementRefusal::CapReached(reached))
            );
        }
    }

    #[test]
    fn a_statement_withdrawn_still_counts() {
        let ana = ana();
        let solutions = betos_solution();
        say(&solutions, request(&ana)).unwrap();
        let withdrawal = WithdrawStatementRequest {
            member_id: ana.id(),
            number: 1,
            solution: 1,
        };
        block_on(withdraw_statement(&problems(), &solutions, withdrawal)).unwrap();

        let again = say(&solutions, request(&ana));

        let reached = CapReached::PerMinute(Wait::Minutes(1));
        assert_eq!(again, refused(StatementRefusal::CapReached(reached)));
    }

    #[test]
    fn the_statement_made_by_posting_a_solution_and_those_of_others_do_not_count() {
        let ana = ana();
        let solutions = InMemorySolutions::default()
            .with_solution(a_solution_by(ana.id(), NOW), 2)
            .with_logged_at(beto().id(), [NOW; 10]);

        let said = say(&solutions, request(&ana));

        assert_eq!(said, Ok(StatementMade::Stored(the_problem())));
    }

    #[test]
    fn what_changes_on_the_site_while_it_is_said_answers_as_if_it_had_been_so_before() {
        let ana = ana();
        for (meanwhile, expected) in [
            (Addressing::NoProblem, SayItAddressesError::NoProblem),
            (Addressing::NoMember, SayItAddressesError::NoMember),
        ] {
            let solutions = betos_solution().meanwhile_addressing(meanwhile);

            assert_eq!(say(&solutions, request(&ana)), Err(expected));
        }
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let ana = ana();
        let solutions = betos_solution();
        solutions.fail();

        assert_eq!(
            say(&solutions, request(&ana)),
            Err(SayItAddressesError::Repository(RepositoryError))
        );
    }
}
