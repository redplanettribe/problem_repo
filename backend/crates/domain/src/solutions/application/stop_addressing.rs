use super::ports::SolutionRepository;
use crate::members::application::RepositoryError;
use crate::problems::PostNumber;
use crate::problems::application::PostRepository;

/// Why a **Solution** was not stopped from addressing a **Problem**. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StopAddressingError {
    /// No **Solution** has the number.
    #[error("no Solution has that number")]
    NoSolution,
    /// Nobody said that the **Solution** addresses a **Problem** with that number, or no
    /// **Problem** has it.
    #[error("nobody said that the Solution addresses that Problem")]
    NotSaid,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// A maintainer takes back what was said wrongly or to abuse the site (spec #333, "Who may say a Solution
/// addresses a Problem, and undo it"): the statement that the **Solution** numbered `number`
/// addresses the **Problem** numbered `problem` is deleted, whoever made it, a **Member** who
/// left the site included.
///
/// Unlike a Member's own undo, it reaches a **Hidden** Solution or Problem, and it may take the
/// Solution's last statement; the Solution stays, addressing none.
///
/// # Errors
///
/// [`StopAddressingError`]: no **Solution** has the number, nobody said that it addresses the
/// **Problem**, or storage failed.
pub async fn stop_addressing<P: PostRepository, S: SolutionRepository>(
    posts: &P,
    solutions: &S,
    number: i64,
    problem: i64,
) -> Result<(), StopAddressingError> {
    if solutions.delete_statement(number, problem).await? {
        return Ok(());
    }
    match posts.state(PostNumber::solution(number)).await? {
        None => Err(StopAddressingError::NoSolution),
        Some(_) => Err(StopAddressingError::NotSaid),
    }
}

#[cfg(test)]
mod tests {
    use pollster::block_on;

    use super::super::fakes::{InMemorySolutions, a_solution_by};
    use super::*;
    use crate::members::application::fakes::{NOW, member};
    use crate::problems::application::PostState;
    use crate::problems::application::fakes::InMemoryPosts;

    /// Ana's **Solution** numbered 1, which she said addresses the **Problem** numbered 7, and a
    /// **Member** who left since said addresses the one numbered 8.
    fn anas_solution() -> InMemorySolutions {
        InMemorySolutions::default()
            .with_solution(a_solution_by(member(1, "ana").id(), NOW), 7)
            .with_statement(8, None, NOW)
    }

    /// The **Posts** on the site beside it: the **Solution** itself and, with a number no Solution
    /// has, a **Problem**.
    fn posts() -> InMemoryPosts {
        InMemoryPosts::default()
            .with_post(PostNumber::solution(1), PostState::Shown)
            .with_post(PostNumber::problem(2), PostState::Shown)
    }

    fn stop(
        solutions: &InMemorySolutions,
        number: i64,
        problem: i64,
    ) -> Result<(), StopAddressingError> {
        block_on(stop_addressing(&posts(), solutions, number, problem))
    }

    /// The numbers of the **Problems** the **Solution** still addresses.
    fn addressed(solutions: &InMemorySolutions) -> Vec<i64> {
        let statements = solutions.statements();
        statements.iter().map(|(problem, _)| *problem).collect()
    }

    #[test]
    fn any_statement_is_taken_apart_a_departed_members_and_the_last_one_included() {
        for solutions in [anas_solution(), anas_solution().all_hidden()] {
            assert_eq!(stop(&solutions, 1, 8), Ok(()));
            assert_eq!(addressed(&solutions), [7]);

            assert_eq!(stop(&solutions, 1, 7), Ok(()));
            assert_eq!(addressed(&solutions), []);
            assert_eq!(solutions.solutions().len(), 1);
        }
    }

    #[test]
    fn what_nobody_said_is_refused_and_every_statement_stays() {
        let solutions = anas_solution();

        assert_eq!(stop(&solutions, 1, 9), Err(StopAddressingError::NotSaid));
        assert_eq!(stop(&solutions, 2, 7), Err(StopAddressingError::NoSolution));
        assert_eq!(addressed(&solutions), [7, 8]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error() {
        let solutions = anas_solution();
        solutions.fail();

        assert_eq!(
            stop(&solutions, 1, 7),
            Err(StopAddressingError::Repository(RepositoryError))
        );
    }
}
