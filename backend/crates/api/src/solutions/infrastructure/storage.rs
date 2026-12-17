//! What the feature's Postgres adapters share.

use domain::members::MemberId;
use domain::members::application::RepositoryError;
use sqlx::PgConnection;

/// Locks the row of the **Member** `member_id` until `transaction` ends, so that their writes
/// run one after the other and their leaving the site waits, and answers whether they are still
/// on it.
///
/// No stronger, so a row that only names the Member may be stored meanwhile: a maintainer
/// removing a **Problem** locks it, then stores a record naming its poster, who may be posting a
/// **Solution** for it, and each would wait for the other.
pub async fn lock_member(
    transaction: &mut PgConnection,
    member_id: MemberId,
) -> Result<bool, sqlx::Error> {
    let member = sqlx::query_scalar!(
        r#"SELECT 1 AS "locked!" FROM members WHERE id = $1 FOR NO KEY UPDATE"#,
        member_id.as_uuid(),
    )
    .fetch_optional(transaction)
    .await?;
    Ok(member.is_some())
}

/// Logs why storage failed, since the use case is told only that it did.
pub fn failed(action: &'static str) -> impl FnOnce(sqlx::Error) -> RepositoryError {
    move |error| {
        tracing::error!(%error, "cannot {action}");
        RepositoryError
    }
}
