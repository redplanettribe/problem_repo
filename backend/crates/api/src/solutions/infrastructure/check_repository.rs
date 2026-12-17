use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::{CapsInForce, StoredPosts};
use domain::solutions::RepositoryAddress;
use domain::solutions::application::{
    CheckBeginning, NewRepositoryCheck, ProposalProblem, PublicCheck, PublicRepository,
    RepositoryCheckRepository,
};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::queries::latest_public_check;
use super::storage::{failed, lock_member};
use crate::problems;

/// The checks of **Repositories** in Postgres, one row per check, however many
/// requests its host took.
pub struct PgRepositoryCheckRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgRepositoryCheckRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl RepositoryCheckRepository for PgRepositoryCheckRepository<'_> {
    async fn visible_problem(
        &self,
        number: i64,
    ) -> Result<Option<ProposalProblem>, RepositoryError> {
        // As nobody, so a Hidden Problem is no Problem here, even to the Member who posted it.
        let problem = problems::by_number(self.pool, number, None)
            .await
            .map_err(failed("read the Problem a Solution is proposed for"))?;
        Ok(problem.map(|problem| ProposalProblem {
            number: problem.number,
            title: problem.title,
        }))
    }

    async fn begin(
        &self,
        check: &NewRepositoryCheck,
        caps: &CapsInForce,
    ) -> Result<CheckBeginning, RepositoryError> {
        let begin = async {
            let mut transaction = self.pool.begin().await?;
            let member_id = check.member_id.as_uuid();
            // Locking the Member's row serialises their checks, so two at once cannot step over
            // the cap, and makes a Member leaving wait.
            if !lock_member(&mut transaction, check.member_id).await? {
                return Ok(CheckBeginning::NoMember);
            }
            let by_the_member =
                checked_after(&mut transaction, check.member_id, caps.counted_after()).await?;
            // No cap on checks reads what the whole site asked for.
            let judged = caps.judge(StoredPosts {
                across_the_site: &[],
                by_the_member: &by_the_member,
            });
            if let Err(reached) = judged {
                return Ok(CheckBeginning::CapReached(reached));
            }
            sqlx::query!(
                "INSERT INTO repository_checks (id, member_id, checked_at, host, asked_path)
                 VALUES ($1, $2, $3, $4, $5)",
                check.id,
                member_id,
                check.checked_at,
                check.address.host().domain_name(),
                check.address.path(),
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(CheckBeginning::Begun)
        };
        begin
            .await
            .map_err(failed("store the check of a Repository"))
    }

    async fn counted_checks(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<Vec<OffsetDateTime>, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            checked_after(&mut connection, member_id, after).await
        };
        read.await
            .map_err(failed("read when a Member's checks were asked for"))
    }

    async fn keep_answer(
        &self,
        check_id: Uuid,
        repository: &PublicRepository,
    ) -> Result<bool, RepositoryError> {
        let kept = sqlx::query!(
            "UPDATE repository_checks
             SET host = $2, host_repository_id = $3, path = $4, licence = $5
             WHERE id = $1",
            check_id,
            repository.host.domain_name(),
            repository.host_repository_id,
            repository.path,
            repository.licence,
        )
        .execute(self.pool)
        .await
        .map_err(failed("keep a host's answer about a Repository"))?;
        Ok(kept.rows_affected() > 0)
    }

    async fn delete_check(&self, check_id: Uuid) -> Result<(), RepositoryError> {
        sqlx::query!("DELETE FROM repository_checks WHERE id = $1", check_id)
            .execute(self.pool)
            .await
            .map_err(failed("delete a check whose host was not asked"))?;
        Ok(())
    }

    async fn latest_public(
        &self,
        member_id: MemberId,
        address: &RepositoryAddress,
        after: OffsetDateTime,
    ) -> Result<Option<PublicCheck>, RepositoryError> {
        let check = latest_public_check(self.pool, member_id, address, after)
            .await
            .map_err(failed("read the check of a Repository"))?;
        Ok(check.map(|check| PublicCheck {
            repository: PublicRepository {
                // The query finds checks on this host alone.
                host: address.host(),
                host_repository_id: check.host_repository_id,
                path: check.path,
                licence: check.licence,
            },
            checked_at: check.checked_at,
        }))
    }

    async fn delete_checks(
        &self,
        checked_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "DELETE FROM repository_checks WHERE checked_at <= $1",
            checked_at_or_before,
        )
        .execute(self.pool)
        .await
        .map_err(failed("delete the old checks of Repositories"))?;
        Ok(())
    }
}

/// When each check `member_id` asked for after `after` was asked for: what their cap counts.
async fn checked_after(
    connection: &mut PgConnection,
    member_id: MemberId,
    after: OffsetDateTime,
) -> Result<Vec<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT checked_at FROM repository_checks WHERE member_id = $1 AND checked_at > $2",
        member_id.as_uuid(),
        after,
    )
    .fetch_all(connection)
    .await
}
