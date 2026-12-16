use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::solutions::WhereToUse;
use domain::solutions::application::{
    AddressStatement, ExistingSolution, NewSolution, PublicRepository, SolutionPosting,
    SolutionRepository,
};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::storage::{failed, lock_member};
use crate::problems;

/// The **Solutions** in Postgres, for the writes a use case makes. It reads `solutions`
/// directly, not through `visible_solutions!`, since a **Hidden** one still holds its
/// **Repository**.
pub struct PgSolutionRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgSolutionRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl SolutionRepository for PgSolutionRepository<'_> {
    async fn with_repository(
        &self,
        repository: &PublicRepository,
        problem: i64,
    ) -> Result<Option<ExistingSolution>, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            existing(&mut connection, repository, problem).await
        };
        read.await
            .map_err(failed("look for the Solution of a Repository"))
    }

    async fn post(
        &self,
        solution: &NewSolution,
        problem: i64,
    ) -> Result<SolutionPosting, RepositoryError> {
        let post = async {
            let mut transaction = self.pool.begin().await?;
            // The Member before the Problem, as every other write of a Member's takes them.
            if !lock_member(&mut transaction, solution.posted_by).await? {
                return Ok(SolutionPosting::NoMember);
            }
            let Some(problem_id) =
                problems::lock_visible_problem(&mut transaction, problem).await?
            else {
                return Ok(SolutionPosting::NoProblem);
            };
            let number = loop {
                if let Some(number) = insert_solution(&mut transaction, solution).await? {
                    break number;
                }
                // Read after the insert was refused, so it sees the post that won. It is gone
                // only if it was removed in between, which frees the Repository.
                let existing = existing(&mut transaction, &solution.repository, problem).await?;
                if let Some(existing) = existing {
                    return Ok(SolutionPosting::AlreadyASolution(existing));
                }
            };
            say_it_addresses(&mut transaction, solution, problem_id).await?;
            transaction.commit().await?;
            Ok(SolutionPosting::Posted(number))
        };
        post.await.map_err(failed("post the Solution"))
    }
}

/// The **Solution** whose **Repository** is `repository`, beside the **Problem** numbered
/// `problem`.
async fn existing(
    connection: &mut PgConnection,
    repository: &PublicRepository,
    problem: i64,
) -> Result<Option<ExistingSolution>, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT solutions.number, solutions.hidden_at IS NOT NULL AS "hidden!",
               said_by AS "said_by?", said_at AS "said_at?"
           FROM solutions
           LEFT JOIN solution_addresses_problem
               ON solution_id = solutions.id
               AND problem_id = (SELECT id FROM problems WHERE problems.number = $3)
           WHERE host = $1 AND host_repository_id = $2"#,
        repository.host.domain_name(),
        repository.host_repository_id,
        problem,
    )
    .fetch_optional(connection)
    .await?;
    Ok(row.map(|row| ExistingSolution {
        number: row.number,
        hidden: row.hidden,
        statement: row.said_at.map(|said_at| AddressStatement {
            said_by: row.said_by.map(MemberId::new),
            said_at,
        }),
    }))
}

/// Stores `solution` and answers the number it took, or `None` when its **Repository** is a
/// **Solution** already. Another post of it that is not stored yet is waited for.
async fn insert_solution(
    transaction: &mut PgConnection,
    solution: &NewSolution,
) -> Result<Option<i64>, sqlx::Error> {
    let NewSolution {
        repository, text, ..
    } = solution;
    sqlx::query_scalar!(
        "INSERT INTO solutions (id, host, host_repository_id, path, licence, name, description,
                                where_to_use, posted_by, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $10)
         ON CONFLICT (host, host_repository_id) DO NOTHING
         RETURNING number",
        solution.id,
        repository.host.domain_name(),
        repository.host_repository_id,
        repository.path,
        repository.licence,
        text.name(),
        text.description(),
        text.where_to_use().map(WhereToUse::as_str),
        solution.posted_by.as_uuid(),
        solution.posted_at,
    )
    .fetch_optional(transaction)
    .await
}

/// Stores that `solution` addresses the **Problem** `problem_id`, said by whoever posts it.
async fn say_it_addresses(
    transaction: &mut PgConnection,
    solution: &NewSolution,
    problem_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         VALUES ($1, $2, $3, $4)",
        solution.id,
        problem_id,
        solution.posted_by.as_uuid(),
        solution.posted_at,
    )
    .execute(transaction)
    .await?;
    Ok(())
}
