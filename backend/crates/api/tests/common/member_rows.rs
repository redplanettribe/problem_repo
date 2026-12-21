//! Single writes to the tables of **Members** and of **Logins** by the tests whose subject is a
//! rule the schema holds, so each answers what the database said, a refusal included. A test
//! about anything else arranges a **Member** with the helpers of `members.rs`.

use sqlx::PgPool;
use sqlx::postgres::PgQueryResult;

/// What the database answered a write.
pub type Outcome = Result<PgQueryResult, sqlx::Error>;

/// Inserts the row of a **Member** alone, with no **Login**, so that a test chooses the folded
/// form of their **Username**.
pub async fn insert_member_row(pool: &PgPool, id: &str, username: &str, folded: &str) -> Outcome {
    sqlx::query(
        "INSERT INTO members (id, username, username_folded, consented_at, consent_version)
         VALUES ($1::uuid, $2, $3, '2026-12-01 10:00:00Z', 1)",
    )
    .bind(id)
    .bind(username)
    .bind(folded)
    .execute(pool)
    .await
}

/// Deletes the row of the **Member** `id`, and nothing that refers to it.
pub async fn delete_member_row(pool: &PgPool, id: &str) -> Outcome {
    sqlx::query("DELETE FROM members WHERE id = $1::uuid")
        .bind(id)
        .execute(pool)
        .await
}

/// Inserts the row of a **Login** of `issuer`, which need not be email.
pub async fn insert_login_row(
    pool: &PgPool,
    member_id: &str,
    issuer: &str,
    subject: &str,
) -> Outcome {
    sqlx::query("INSERT INTO logins (member_id, issuer, subject) VALUES ($1::uuid, $2, $3)")
        .bind(member_id)
        .bind(issuer)
        .bind(subject)
        .execute(pool)
        .await
}

/// Inserts the row of a session, of nobody when `member_id` is `None`.
pub async fn insert_session_row(
    pool: &PgPool,
    member_id: Option<&str>,
    token_hash: &[u8],
) -> Outcome {
    sqlx::query(
        "INSERT INTO sessions (token_hash, member_id, created_at, last_seen_at)
         VALUES ($1, $2::uuid, '2026-12-01 10:00:00Z', '2026-12-01 10:00:00Z')",
    )
    .bind(token_hash)
    .bind(member_id)
    .execute(pool)
    .await
}

/// Inserts the row of a login attempt, whose verification and hold a test gives apart, as the
/// schema refuses.
pub async fn insert_login_attempt_row(
    pool: &PgPool,
    token: &str,
    tries_left: i64,
    verified_at: Option<&str>,
    hold_expires_at: Option<&str>,
) -> Outcome {
    sqlx::query(
        "INSERT INTO login_attempts
             (token_hash, address, code_hash, tries_left, code_expires_at, verified_at,
              hold_expires_at)
         VALUES (sha256($1::bytea), 'ana@example.test', sha256('123456'), $2,
                 '2026-12-01 10:10:00Z', $3::timestamptz, $4::timestamptz)",
    )
    .bind(token.as_bytes())
    .bind(tries_left)
    .bind(verified_at)
    .bind(hold_expires_at)
    .execute(pool)
    .await
}

/// Sets where every login attempt leads to `destination`, whether or not it is on the list.
pub async fn set_login_destination(pool: &PgPool, destination: &str) -> Outcome {
    sqlx::query("UPDATE login_attempts SET destination = $1")
        .bind(destination)
        .execute(pool)
        .await
}

/// Inserts two rows of the record of sent **Login codes** that are the same in every column.
pub async fn insert_two_equal_login_code_sends(pool: &PgPool) -> Outcome {
    sqlx::query(
        "INSERT INTO sent_login_codes (address, client, sent_at) VALUES
         ('ana@example.test', '203.0.113.7', '2026-12-01 10:00:00Z'),
         ('ana@example.test', '203.0.113.7', '2026-12-01 10:00:00Z')",
    )
    .execute(pool)
    .await
}

/// Retires the **Username** whose folded form is `folded`, though nobody left the site.
pub async fn insert_retired_username_row(pool: &PgPool, folded: &str) -> Outcome {
    sqlx::query("INSERT INTO retired_usernames (username_folded) VALUES ($1)")
        .bind(folded)
        .execute(pool)
        .await
}

/// Inserts the record of the departure of `member_id`, who is no **Member**.
pub async fn insert_departure_row(pool: &PgPool, member_id: &str) -> Outcome {
    sqlx::query(
        "INSERT INTO departures (member_id, departed_at) VALUES ($1::uuid, '2026-12-01 10:00:00Z')",
    )
    .bind(member_id)
    .execute(pool)
    .await
}

/// Clears the id every departure holds, however recent it is.
pub async fn clear_departed_member_ids(pool: &PgPool) -> Outcome {
    sqlx::query("UPDATE departures SET member_id = NULL")
        .execute(pool)
        .await
}

/// Records on every **Login** a block for `reason`, whether or not it is one of the four, which
/// the maintainer's command refuses to read.
pub async fn set_block_reason(pool: &PgPool, reason: &str) -> Outcome {
    sqlx::query("UPDATE logins SET blocked_until = now() + interval '1 day', blocked_reason = $1")
        .bind(reason)
        .execute(pool)
        .await
}

/// Records on every **Login** when a block ends and no reason for it.
pub async fn set_block_end_without_a_reason(pool: &PgPool) -> Outcome {
    sqlx::query("UPDATE logins SET blocked_until = now()")
        .execute(pool)
        .await
}

/// Records on every **Login** why it is blocked and not until when.
pub async fn set_block_reason_without_an_end(pool: &PgPool) -> Outcome {
    sqlx::query("UPDATE logins SET blocked_reason = 'spam'")
        .execute(pool)
        .await
}

/// Inserts an entry of the **Block list** that ends in a day, for a hash of any length and a
/// reason that need not be one of the four.
pub async fn insert_block_list_row(pool: &PgPool, login_hash: &[u8], reason: &str) -> Outcome {
    sqlx::query(
        "INSERT INTO block_list (login_hash, blocked_reason, blocked_until)
         VALUES ($1, $2, now() + interval '1 day')",
    )
    .bind(login_hash)
    .bind(reason)
    .execute(pool)
    .await
}
