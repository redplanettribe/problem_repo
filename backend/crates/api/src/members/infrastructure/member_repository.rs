use domain::members::application::{MemberRepository, RepositoryError};
use domain::members::{EmailAddress, MemberId};
use sqlx::PgPool;

use super::{EMAIL_ISSUER, failed};

/// The **Members** and their **Logins** in Postgres (ADR 0012).
pub struct PgMemberRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgMemberRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl MemberRepository for PgMemberRepository<'_> {
    async fn find_by_email_login(
        &self,
        address: &EmailAddress,
    ) -> Result<Option<MemberId>, RepositoryError> {
        let member_id = sqlx::query_scalar!(
            "SELECT member_id FROM logins WHERE issuer = $1 AND subject = $2",
            EMAIL_ISSUER,
            address.as_str(),
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("read the Login"))?;
        Ok(member_id.map(MemberId::new))
    }
}
