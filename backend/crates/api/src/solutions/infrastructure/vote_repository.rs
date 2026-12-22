use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::Voting;
use domain::solutions::application::{NamedSolution, SolutionVoteRepository};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::storage::failed;
use crate::problems::{VoteFound, cast_failed};

/// The **Votes** on **Solutions** in Postgres. Each write is one statement, which finds the
/// **Solution** among those anyone can see, as `visible_solutions!` decides for the reads, so a
/// **Hidden** one is no **Solution** here, even to the **Member** it is **posted by**.
pub struct PgSolutionVoteRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgSolutionVoteRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl SolutionVoteRepository for PgSolutionVoteRepository<'_> {
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        cast_at: OffsetDateTime,
    ) -> Result<Voting<NamedSolution>, RepositoryError> {
        // A Vote already held is left as it was, `cast_at` included. The Solution's
        // `updated_at` is not touched: a Vote is not a change to the Solution.
        let found = sqlx::query_as!(
            VoteFound,
            r#"WITH solution AS (
                   SELECT id, name FROM solutions WHERE number = $1 AND hidden_at IS NULL
               ), member AS (
                   SELECT id FROM members WHERE id = $2
               ), cast_vote AS (
                   INSERT INTO solution_votes (solution_id, member_id, cast_at)
                   SELECT solution.id, member.id, $3 FROM solution, member
                   ON CONFLICT (solution_id, member_id) DO NOTHING
               )
               SELECT (SELECT name FROM solution) AS title,
                      EXISTS (SELECT 1 FROM member) AS "member_exists!""#,
            number,
            member_id.as_uuid(),
            cast_at,
        )
        .fetch_one(self.pool)
        .await;
        match found {
            Ok(found) => Ok(found.voting(|name| NamedSolution { number, name })),
            Err(error) => cast_failed(
                error,
                "solution_votes_member_id_fkey",
                "solution_votes_solution_id_fkey",
            ),
        }
    }

    async fn withdraw(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Voting<NamedSolution>, RepositoryError> {
        let found = sqlx::query_as!(
            VoteFound,
            r#"WITH solution AS (
                   SELECT id, name FROM solutions WHERE number = $1 AND hidden_at IS NULL
               ), withdrawn AS (
                   DELETE FROM solution_votes USING solution
                   WHERE solution_votes.solution_id = solution.id
                     AND solution_votes.member_id = $2
               )
               SELECT (SELECT name FROM solution) AS title,
                      EXISTS (SELECT 1 FROM members WHERE id = $2) AS "member_exists!""#,
            number,
            member_id.as_uuid(),
        )
        .fetch_one(self.pool)
        .await
        .map_err(failed("withdraw the Vote"))?;
        Ok(found.voting(|name| NamedSolution { number, name }))
    }
}
