use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::{RemovedVotes, VoteRepository, VotedProblem, Voting};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::storage::failed;
use super::vote_found::{VoteFound, cast_failed};
use crate::comments;

/// The **Votes** on **Problems** in Postgres. A **Member's** cast and withdraw are one statement
/// each, which finds the **Problem** among those anyone can see, as `visible_problems!` decides
/// for the reads, so a **Hidden** one is no **Problem** here, even to the **Member** it is
/// **posted by**; the maintainer's removal is one transaction, which reaches every Problem,
/// every **Solution** and every **Comment**.
pub struct PgVoteRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgVoteRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl VoteRepository for PgVoteRepository<'_> {
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        cast_at: OffsetDateTime,
    ) -> Result<Voting<VotedProblem>, RepositoryError> {
        // A Vote already held is left as it was, `cast_at` included. The Problem's
        // `updated_at` is not touched: a Vote is not a change to the Problem.
        let found = sqlx::query_as!(
            VoteFound,
            r#"WITH problem AS (
                   SELECT id, title FROM problems WHERE number = $1 AND hidden_at IS NULL
               ), member AS (
                   SELECT id FROM members WHERE id = $2
               ), cast_vote AS (
                   INSERT INTO votes (problem_id, member_id, cast_at)
                   SELECT problem.id, member.id, $3 FROM problem, member
                   ON CONFLICT (problem_id, member_id) DO NOTHING
               )
               SELECT (SELECT title FROM problem) AS title,
                      EXISTS (SELECT 1 FROM member) AS "member_exists!""#,
            number,
            member_id.as_uuid(),
            cast_at,
        )
        .fetch_one(self.pool)
        .await;
        match found {
            Ok(found) => Ok(found.voting(|title| VotedProblem { number, title })),
            Err(error) => cast_failed(error, "votes_member_id_fkey", "votes_problem_id_fkey"),
        }
    }

    async fn withdraw(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Voting<VotedProblem>, RepositoryError> {
        let found = sqlx::query_as!(
            VoteFound,
            r#"WITH problem AS (
                   SELECT id, title FROM problems WHERE number = $1 AND hidden_at IS NULL
               ), withdrawn AS (
                   DELETE FROM votes USING problem
                   WHERE votes.problem_id = problem.id AND votes.member_id = $2
               )
               SELECT (SELECT title FROM problem) AS title,
                      EXISTS (SELECT 1 FROM members WHERE id = $2) AS "member_exists!""#,
            number,
            member_id.as_uuid(),
        )
        .fetch_one(self.pool)
        .await
        .map_err(failed("withdraw the Vote"))?;
        Ok(found.voting(|title| VotedProblem { number, title }))
    }

    async fn remove_every_vote_of(
        &self,
        member_id: MemberId,
    ) -> Result<RemovedVotes, RepositoryError> {
        // One transaction: every Vote goes, Hidden ones and those on a Hidden Post too, or
        // none. The Comments, the Problems, then the Solutions, as the erasure of a Member takes
        // them.
        let remove = async {
            let mut transaction = self.pool.begin().await?;
            let id = member_id.as_uuid();
            let on_comments = comments::delete_votes_cast_by(&mut transaction, member_id).await?;
            let on_problems = sqlx::query!("DELETE FROM votes WHERE member_id = $1", id)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
            let on_solutions = sqlx::query!("DELETE FROM solution_votes WHERE member_id = $1", id)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
            transaction.commit().await?;
            Ok(RemovedVotes {
                on_problems,
                on_solutions,
                on_comments,
            })
        };
        remove.await.map_err(failed("remove the Member's Votes"))
    }
}
