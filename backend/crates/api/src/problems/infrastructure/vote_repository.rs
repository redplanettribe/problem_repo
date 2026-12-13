use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::{VoteRepository, VotedProblem, Voting};
use sqlx::PgPool;
use time::OffsetDateTime;

/// The **Votes** in Postgres. Each write is one statement. A **Member's** cast and withdraw
/// find the **Problem** among those anyone can see, as `visible_problems!` decides for the
/// reads, so a **Hidden** one is no **Problem** here, even to the **Member** it is
/// **posted by**; the maintainer's removal reaches every Problem.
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

/// What a write's statement found: the title of the **Problem**, when anyone can see it, and
/// whether the **Member** is still on the site.
struct Found {
    title: Option<String>,
    member_exists: bool,
}

impl Found {
    fn voting(self, number: i64) -> Voting {
        match self {
            Self {
                member_exists: false,
                ..
            } => Voting::NoMember,
            Self { title: None, .. } => Voting::NoProblem,
            Self {
                title: Some(title), ..
            } => Voting::Done(VotedProblem { number, title }),
        }
    }
}

impl VoteRepository for PgVoteRepository<'_> {
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        cast_at: OffsetDateTime,
    ) -> Result<Voting, RepositoryError> {
        // A Vote already held is left as it was, `cast_at` included. The Problem's
        // `updated_at` is not touched: a Vote is not a change to the Problem.
        let found = sqlx::query_as!(
            Found,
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
            Ok(found) => Ok(found.voting(number)),
            // The Member left the site between the statement's read and its insert.
            Err(error) if broke("votes_member_id_fkey", &error) => Ok(Voting::NoMember),
            Err(error) if broke("votes_problem_id_fkey", &error) => Ok(Voting::NoProblem),
            Err(error) => Err(failed("cast the Vote")(error)),
        }
    }

    async fn withdraw(&self, number: i64, member_id: MemberId) -> Result<Voting, RepositoryError> {
        let found = sqlx::query_as!(
            Found,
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
        Ok(found.voting(number))
    }

    async fn remove_every_vote_of(&self, member_id: MemberId) -> Result<u64, RepositoryError> {
        // One statement, so one transaction: every Vote goes, on a Hidden Problem too, or none.
        let removed = sqlx::query!(
            "DELETE FROM votes WHERE member_id = $1",
            member_id.as_uuid()
        )
        .execute(self.pool)
        .await
        .map_err(failed("remove the Member's Votes"))?;
        Ok(removed.rows_affected())
    }
}

/// Whether `error` is a write that broke the constraint named `constraint`.
fn broke(constraint: &str, error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .is_some_and(|error| error.constraint() == Some(constraint))
}

/// Logs why storage failed, since the use case is told only that it did.
fn failed(action: &'static str) -> impl FnOnce(sqlx::Error) -> RepositoryError {
    move |error| {
        tracing::error!(%error, "cannot {action}");
        RepositoryError
    }
}
