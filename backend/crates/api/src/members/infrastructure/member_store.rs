use domain::members::Member;
use sqlx::PgConnection;

use super::EMAIL_ISSUER;

/// Stores a new **Member** and the email **Login** that recognises them when they return.
///
/// `address` is the address as the **Login** keeps it, trimmed and lowercased (ADR 0012).
/// It takes a connection so that the caller can make both rows, and whatever else becoming a
/// **Member** writes, one transaction: `PgMemberRepository::create` does, and the tests'
/// helper stores a **Member** with it directly.
///
/// # Errors
///
/// The database's refusal: among others, a **Username** whose folded form is taken
/// (`members_username_folded_key`) and an address that already is a **Login** (`logins_pkey`).
pub async fn insert_member(
    connection: &mut PgConnection,
    member: &Member,
    address: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO members (id, username, username_folded, consented_at, consent_version)
         VALUES ($1, $2, $3, $4, $5)",
        member.id().as_uuid(),
        member.username().as_typed(),
        member.username().folded(),
        member.consented_at(),
        i64::from(member.consent_version()),
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "INSERT INTO logins (issuer, subject, member_id) VALUES ($1, $2, $3)",
        EMAIL_ISSUER,
        address,
        member.id().as_uuid(),
    )
    .execute(&mut *connection)
    .await?;
    Ok(())
}
