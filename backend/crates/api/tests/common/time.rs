//! Time passing, by rewriting a row's timestamps into the past: production has no clock to
//! move, and nothing sleeps.

use sqlx::PgPool;

/// Lets `interval` (Postgres syntax, such as `59 minutes`) pass for every login attempt and
/// **Pending login**, by moving when its code expires, when it was verified and when its hold
/// ends that far into the past. Nothing sleeps.
pub async fn let_login_attempts_age(pool: &PgPool, interval: &str) {
    sqlx::query(
        "UPDATE login_attempts
         SET code_expires_at = code_expires_at - $1::interval,
             verified_at = verified_at - $1::interval,
             hold_expires_at = hold_expires_at - $1::interval",
    )
    .bind(interval)
    .execute(pool)
    .await
    .unwrap();
}

/// Lets `interval` (Postgres syntax, such as `29 days`) pass for every session, by moving when
/// it started and when it was last seen that far into the past. Nothing sleeps.
pub async fn let_time_pass(pool: &PgPool, interval: &str) {
    sqlx::query(
        "UPDATE sessions
         SET created_at = created_at - $1::interval, last_seen_at = last_seen_at - $1::interval",
    )
    .bind(interval)
    .execute(pool)
    .await
    .unwrap();
}
