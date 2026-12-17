use super::ports::{ProposalProblem, RepositoryCheckRepository, SolutionRepository, Withdrawal};
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::solutions::WithdrawalRefusal;

/// A **Member** undoing their statement that a **Solution** addresses a **Problem**.
#[derive(Debug, Clone, Copy)]
pub struct WithdrawStatementRequest {
    /// The **Member** who undoes it, logged in.
    pub member_id: MemberId,
    /// The public number of the **Problem** (ADR 0018).
    pub number: i64,
    /// The public number of the **Solution**.
    pub solution: i64,
}

/// Why a statement was not withdrawn. Nothing changed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WithdrawStatementError {
    /// No **Problem** anyone can see has the number, as when it is **Hidden**.
    #[error("no Problem anyone can see has the number")]
    NoProblem,
    /// No **Solution** anyone can see has the number, as when it is **Hidden**.
    #[error("no Solution anyone can see has the number")]
    NoSolution {
        /// The **Problem** whose page it was asked from.
        problem: ProposalProblem,
    },
    /// The statement may not be withdrawn.
    #[error("the statement may not be withdrawn")]
    Refused {
        /// The **Problem** it is about.
        problem: ProposalProblem,
        /// Why not.
        #[source]
        refusal: WithdrawalRefusal,
    },
    /// The **Member** left the site meanwhile.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Withdraws a **Member's** statement that a **Solution** addresses a **Problem** (spec #333,
/// "Who may say a Solution addresses a Problem, and undo it"), and answers the **Problem**. One
/// that nobody makes any more is answered the same, so undoing twice is a success each time.
///
/// Only who said it may, and never the Solution's last statement, counting those about a
/// **Hidden** Problem. Neither the Member's consent nor a block is asked about, since it only
/// takes something off the site, as removing does (ADR 0020). As for a **Vote**, a statement
/// about a Hidden Problem or a Hidden Solution stays until it is shown again.
///
/// # Errors
///
/// [`WithdrawStatementError`], naming the first check that failed, or that the Member left the
/// site meanwhile, or that storage failed.
pub async fn withdraw_statement<C: RepositoryCheckRepository, S: SolutionRepository>(
    checks: &C,
    solutions: &S,
    request: WithdrawStatementRequest,
) -> Result<ProposalProblem, WithdrawStatementError> {
    let problem = checks
        .visible_problem(request.number)
        .await?
        .ok_or(WithdrawStatementError::NoProblem)?;
    match solutions
        .withdraw_statement(request.member_id, request.solution, problem.number)
        .await?
    {
        Withdrawal::Withdrawn => Ok(problem),
        Withdrawal::Refused(refusal) => Err(WithdrawStatementError::Refused { problem, refusal }),
        Withdrawal::NoSolution => Err(WithdrawStatementError::NoSolution { problem }),
        Withdrawal::NoMember => Err(WithdrawStatementError::NoMember),
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;

    use super::super::fakes::{InMemoryChecks, InMemorySolutions, a_solution_by};
    use super::*;
    use crate::members::application::fakes::{NOW, member};

    fn ana() -> MemberId {
        member(1, "ana").id()
    }

    fn beto() -> MemberId {
        member(2, "beto").id()
    }

    fn the_problem() -> ProposalProblem {
        ProposalProblem {
            number: 1,
            title: "No pharmacy opens at night".to_owned(),
        }
    }

    /// Beto's **Solution**, which he said addresses the **Problem** numbered 2.
    fn betos_solution() -> InMemorySolutions {
        InMemorySolutions::default().with_solution(a_solution_by(beto(), NOW), 2)
    }

    /// The same, which Ana said addresses the **Problem** numbered 1 too.
    fn said_by_ana_too() -> InMemorySolutions {
        betos_solution().with_statement(1, Some(ana()), NOW)
    }

    /// `member_id` undoing that the **Solution** numbered 1 addresses the **Problem** numbered 1,
    /// the only one anyone can see.
    fn withdraw(
        solutions: &InMemorySolutions,
        member_id: MemberId,
    ) -> Result<ProposalProblem, WithdrawStatementError> {
        withdraw_about(solutions, member_id, 1, 1)
    }

    fn withdraw_about(
        solutions: &InMemorySolutions,
        member_id: MemberId,
        number: i64,
        solution: i64,
    ) -> Result<ProposalProblem, WithdrawStatementError> {
        let checks = InMemoryChecks::default().with_problem(1, &the_problem().title);
        let request = WithdrawStatementRequest {
            member_id,
            number,
            solution,
        };
        block_on(withdraw_statement(&checks, solutions, request))
    }

    fn refused(refusal: WithdrawalRefusal) -> Result<ProposalProblem, WithdrawStatementError> {
        Err(WithdrawStatementError::Refused {
            problem: the_problem(),
            refusal,
        })
    }

    /// The numbers of the **Problems** the **Solution** still addresses.
    fn addressed(solutions: &InMemorySolutions) -> Vec<i64> {
        let statements = solutions.statements();
        statements.iter().map(|(problem, _)| *problem).collect()
    }

    #[test]
    fn who_said_it_withdraws_it_and_doing_it_twice_is_a_success_each_time() {
        let solutions = said_by_ana_too();

        assert_eq!(withdraw(&solutions, ana()), Ok(the_problem()));
        assert_eq!(withdraw(&solutions, ana()), Ok(the_problem()));

        assert_eq!(addressed(&solutions), [2]);
    }

    #[test]
    fn nobody_else_withdraws_it_not_even_the_solutions_poster() {
        let by_one_who_left = betos_solution().with_statement(1, None, NOW);
        for solutions in [said_by_ana_too(), by_one_who_left] {
            let withdrawn = withdraw(&solutions, beto());

            assert_eq!(withdrawn, refused(WithdrawalRefusal::NotTheirs));
            assert_eq!(addressed(&solutions), [2, 1]);
        }
    }

    #[test]
    fn the_last_statement_stays_and_one_about_a_problem_nobody_sees_counts_toward_it() {
        let only = InMemorySolutions::default().with_solution(a_solution_by(ana(), NOW), 1);

        assert_eq!(withdraw(&only, ana()), refused(WithdrawalRefusal::Last));
        assert_eq!(addressed(&only), [1]);
        // The Problem numbered 2 is one nobody can see.
        assert_eq!(withdraw(&said_by_ana_too(), ana()), Ok(the_problem()));
    }

    #[test]
    fn a_problem_or_a_solution_nobody_can_see_is_none_and_keeps_its_statements() {
        let solutions = said_by_ana_too();
        let hidden = said_by_ana_too().all_hidden();
        let no_solution = || {
            Err(WithdrawStatementError::NoSolution {
                problem: the_problem(),
            })
        };

        assert_eq!(
            withdraw_about(&solutions, beto(), 2, 1),
            Err(WithdrawStatementError::NoProblem)
        );
        assert_eq!(withdraw_about(&solutions, ana(), 1, 2), no_solution());
        assert_eq!(withdraw(&hidden, ana()), no_solution());
        assert_eq!(addressed(&solutions), [2, 1]);
        assert_eq!(addressed(&hidden), [2, 1]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let solutions = said_by_ana_too();
        solutions.fail();

        assert_eq!(
            withdraw(&solutions, ana()),
            Err(WithdrawStatementError::Repository(RepositoryError))
        );
    }
}
