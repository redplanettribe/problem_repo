use domain::members::{Block, EmailAddress, MemberId};
use domain::reports::ReportReason;
use hmac::{Hmac, KeyInit as _, Mac as _};
use sha2::Sha256;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::EMAIL_ISSUER;

/// `BLOCK_LIST_KEY`, the secret that keys the hash a departed **Blocked** **Login** is listed
/// under (ADR 0020), so the list names no address and an address cannot be guessed and checked
/// against it without the key. Losing or replacing it voids the list, which the ADR accepts.
#[derive(Clone)]
pub struct BlockListKey(Hmac<Sha256>);

impl BlockListKey {
    /// The key whose bytes are `key`'s, as the environment gives it, or `None` when it is
    /// empty, which would key nothing.
    #[must_use]
    pub fn new(key: &str) -> Option<Self> {
        if key.is_empty() {
            return None;
        }
        // HMAC takes a key of any length, so this refuses nothing.
        <Hmac<Sha256>>::new_from_slice(key.as_bytes())
            .ok()
            .map(Self)
    }

    /// The HMAC-SHA-256 of the **Login** `issuer` and `subject` under this key, which is what
    /// the block list keeps of it.
    ///
    /// Each part is written after its length, so no two different pairs hash alike because
    /// they read the same once joined, as `ab` and `c` would against `a` and `bc`.
    #[must_use]
    pub fn login_hash(&self, issuer: &str, subject: &str) -> [u8; 32] {
        let mut mac = self.0.clone();
        for part in [issuer, subject] {
            mac.update(&(part.len() as u64).to_be_bytes());
            mac.update(part.as_bytes());
        }
        mac.finalize().into_bytes().into()
    }

    /// What the block list keeps of the email **Login** `address`.
    #[must_use]
    pub fn email_login_hash(&self, address: &EmailAddress) -> [u8; 32] {
        self.login_hash(EMAIL_ISSUER, address.as_str())
    }
}

/// Never prints the key, so it cannot reach a log through `{:?}`.
impl std::fmt::Debug for BlockListKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("BlockListKey(..)")
    }
}

/// Lists the block of each **Login** of the **Member** `member_id` that is **Blocked** at
/// `departed_at`, under the hash of its issuer and subject, in place of any entry the Login
/// had (ADR 0020). It reads the Logins, so it runs before they are deleted, in the transaction
/// that erases the Member; nothing it writes names the Member, their **Username** or when they
/// left.
pub(super) async fn list_blocks_of(
    connection: &mut PgConnection,
    key: &BlockListKey,
    member_id: MemberId,
    departed_at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let blocked = sqlx::query!(
        r#"SELECT issuer, subject, blocked_until AS "blocked_until!",
                  blocked_reason AS "blocked_reason!"
           FROM logins WHERE member_id = $1 AND blocked_until > $2"#,
        member_id.as_uuid(),
        departed_at,
    )
    .fetch_all(&mut *connection)
    .await?;
    for login in blocked {
        let login_hash = key.login_hash(&login.issuer, &login.subject);
        sqlx::query!(
            "INSERT INTO block_list (login_hash, blocked_reason, blocked_until)
             VALUES ($1, $2, $3)
             ON CONFLICT (login_hash) DO UPDATE
             SET blocked_reason = excluded.blocked_reason, blocked_until = excluded.blocked_until",
            login_hash.as_slice(),
            login.blocked_reason,
            login.blocked_until,
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// Takes the entry of the email **Login** `address` off the block list and answers its block,
/// lapsed or not, or `None` when the list holds none.
pub(super) async fn take_listed_block(
    connection: &mut PgConnection,
    key: &BlockListKey,
    address: &EmailAddress,
) -> Result<Option<Block>, sqlx::Error> {
    let login_hash = key.email_login_hash(address);
    let listed = sqlx::query!(
        "DELETE FROM block_list WHERE login_hash = $1 RETURNING blocked_reason, blocked_until",
        login_hash.as_slice(),
    )
    .fetch_optional(connection)
    .await?;
    let Some(listed) = listed else {
        return Ok(None);
    };
    // The schema holds one of the four names; a fifth would be a migration the code missed.
    let reason = ReportReason::from_name(&listed.blocked_reason)
        .ok_or_else(|| sqlx::Error::Decode("a listed block has no reason the site knows".into()))?;
    Ok(Some(Block::from_storage(reason, listed.blocked_until)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn an_empty_key_is_no_key() {
        assert!(BlockListKey::new("").is_none());
    }

    fn key() -> BlockListKey {
        BlockListKey::new("not-a-secret").unwrap()
    }

    #[test]
    fn two_pairs_that_read_the_same_once_joined_hash_differently() {
        let hash = key().login_hash("email", "ana@correo.com");

        assert_ne!(hash, key().login_hash("emaila", "na@correo.com"));
        assert_ne!(hash, key().login_hash("emailana@correo.com", ""));
        assert_ne!(hash, key().login_hash("", "emailana@correo.com"));
    }

    #[test]
    fn the_same_login_under_the_same_key_hashes_alike_and_under_another_key_does_not() {
        let hash = key().login_hash("email", "ana@correo.com");

        assert_eq!(hash, key().login_hash("email", "ana@correo.com"));
        assert_ne!(
            hash,
            BlockListKey::new("another")
                .unwrap()
                .login_hash("email", "ana@correo.com")
        );
    }

    #[test]
    fn the_hash_is_the_hmac_sha256_of_each_part_after_its_length() {
        let mut message = Vec::new();
        message.extend_from_slice(&5_u64.to_be_bytes());
        message.extend_from_slice(b"email");
        message.extend_from_slice(&14_u64.to_be_bytes());
        message.extend_from_slice(b"ana@correo.com");
        let mut mac = <Hmac<Sha256>>::new_from_slice(b"not-a-secret").unwrap();
        mac.update(&message);
        let expected: [u8; 32] = mac.finalize().into_bytes().into();

        assert_eq!(key().login_hash("email", "ana@correo.com"), expected);
    }

    #[test]
    fn the_key_is_never_printed() {
        assert_eq!(format!("{:?}", key()), "BlockListKey(..)");
    }
}
