use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::CapsInForce;
use domain::problems::application::CountedPosts;
use domain::solutions::WhereToUse;
use domain::solutions::application::{
    AddressStatement, ExistingSolution, NewSolution, PublicRepository, SolutionPosting,
    SolutionRepository,
};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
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
        caps: &CapsInForce,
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
            // Looked for before the caps are judged, since no cap refuses what is never counted.
            // It sees what another post of this Member's stored, which the lock waited for.
            let already = existing(&mut transaction, &solution.repository, problem).await?;
            if let Some(existing) = already {
                return Ok(SolutionPosting::AlreadyASolution(existing));
            }
            // Other Members' posts are not locked out, so the site-wide caps may overshoot by a
            // few (ADR 0019).
            let counted =
                counted_posts(&mut transaction, solution.posted_by, caps.counted_after()).await?;
            let fills_site_cap = match caps.judge(counted.stored()) {
                Ok(fills_site_cap) => fills_site_cap,
                Err(reached) => return Ok(SolutionPosting::CapReached(reached)),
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
            Ok(SolutionPosting::Posted {
                number,
                fills_site_cap,
            })
        };
        post.await.map_err(failed("post the Solution"))
    }

    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            counted_posts(&mut connection, member_id, after).await
        };
        read.await
            .map_err(failed("read when the Solutions the caps count were posted"))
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

/// When each **Solution** posted after `after` was posted, across the site and by the **Member**
/// `member_id`, a **Hidden** one and the record of a **Removed** one included (ADR 0019,
/// ADR 0022).
async fn counted_posts(
    connection: &mut PgConnection,
    member_id: MemberId,
    after: OffsetDateTime,
) -> Result<CountedPosts, sqlx::Error> {
    let posts = sqlx::query!(
        r#"SELECT created_at AS "posted_at!", posted_by FROM solutions WHERE created_at > $1
           UNION ALL
           SELECT posted_at, posted_by FROM removed_posts
           WHERE kind = 'solution' AND posted_at > $1"#,
        after,
    )
    .fetch_all(connection)
    .await?;
    let member_id = member_id.as_uuid();
    Ok(CountedPosts {
        by_the_member: posts
            .iter()
            .filter(|post| post.posted_by == Some(member_id))
            .map(|post| post.posted_at)
            .collect(),
        across_the_site: posts.into_iter().map(|post| post.posted_at).collect(),
    })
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
