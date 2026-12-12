use domain::members::application::{
    delete_ended_sessions, delete_expired_login_attempts, delete_old_send_records,
    forget_old_departures, lift_lapsed_blocks,
};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::infrastructure::{
    BlockListKey, PgLoginAttemptRepository, PgMemberRepository, PgSessionRepository,
};
use crate::cleanup::CleanUpError;

/// Deletes what Member login no longer uses, as of now: the sessions that have ended, the
/// login attempts whose **Login code** ran out unverified, the **Pending logins** older than
/// an hour, and the records of **Login codes** sent more than 24 hours ago, which no cap
/// counts any more. It also lets the records of departures age: the **Member** id is cleared
/// from one older than 8 days, and one older than 5 years is deleted (ADR 0017). And it lifts
/// every block whose review date has passed, on a **Login** and on the block list (ADR 0020);
/// `block_list_key` is what that list is keyed under, though deleting by date hashes nothing.
///
/// The hourly cleanup runs it (ADR 0011). One deletion that fails does not stop the next.
///
/// # Errors
///
/// [`CleanUpError`] when the database refused.
pub async fn clean_up(pool: &PgPool, block_list_key: &BlockListKey) -> Result<(), CleanUpError> {
    let now = OffsetDateTime::now_utc();
    let sessions = delete_ended_sessions(&PgSessionRepository::new(pool), now).await;
    let attempts = PgLoginAttemptRepository::new(pool);
    let login_attempts = delete_expired_login_attempts(&attempts, now).await;
    let send_records = delete_old_send_records(&attempts, now).await;
    let members = PgMemberRepository::new(pool, block_list_key);
    let departures = forget_old_departures(&members, now).await;
    let blocks = lift_lapsed_blocks(&members, now).await;
    sessions
        .and(login_attempts)
        .and(send_records)
        .and(departures)
        .and(blocks)
        .map_err(|_| CleanUpError)
}
