use time::{Duration, OffsetDateTime};

use super::MemberId;

/// The key of a session: the SHA-256 hash of the random token its cookie carries (ADR 0011).
///
/// Only the hash is ever stored, so a leaked database holds no live session. The adapter does
/// the hashing; here it is 32 opaque bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionTokenHash([u8; 32]);

impl SessionTokenHash {
    /// The key wrapping `hash`, which the adapter computed from the token.
    #[must_use]
    pub const fn new(hash: [u8; 32]) -> Self {
        Self(hash)
    }

    /// The hash as the bytes adapters store.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

/// A **Member** being logged in on one device (ADR 0011).
///
/// It ends after [`Session::IDLE_LIMIT`] without activity or [`Session::ABSOLUTE_LIFETIME`]
/// after it started, whichever comes first. A session that ended is no session: every lookup
/// ignores it, whether or not the hourly cleanup has deleted it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    token_hash: SessionTokenHash,
    member_id: MemberId,
    created_at: OffsetDateTime,
    last_seen_at: OffsetDateTime,
}

impl Session {
    /// How long a session lasts however active the **Member** is. The cookie's `Max-Age` is
    /// this too, because the cookie is never renewed.
    pub const ABSOLUTE_LIFETIME: Duration = Duration::days(90);

    /// How long a session lasts without activity.
    pub const IDLE_LIMIT: Duration = Duration::days(30);

    /// How far apart recorded activity is: a **Member** who browses must not cause a write on
    /// every page.
    pub const ACTIVITY_INTERVAL: Duration = Duration::hours(1);

    /// The session that starts at `now` for the **Member** `member_id`, keyed by `token_hash`.
    #[must_use]
    pub const fn start(
        token_hash: SessionTokenHash,
        member_id: MemberId,
        now: OffsetDateTime,
    ) -> Self {
        Self {
            token_hash,
            member_id,
            created_at: now,
            last_seen_at: now,
        }
    }

    /// Rebuilds a session an adapter read from storage; nothing is validated.
    #[must_use]
    pub const fn from_storage(
        token_hash: SessionTokenHash,
        member_id: MemberId,
        created_at: OffsetDateTime,
        last_seen_at: OffsetDateTime,
    ) -> Self {
        Self {
            token_hash,
            member_id,
            created_at,
            last_seen_at,
        }
    }

    /// The session's key.
    #[must_use]
    pub const fn token_hash(&self) -> SessionTokenHash {
        self.token_hash
    }

    /// The **Member** who is logged in.
    #[must_use]
    pub const fn member_id(&self) -> MemberId {
        self.member_id
    }

    /// When the **Member** logged in on this device.
    #[must_use]
    pub const fn created_at(&self) -> OffsetDateTime {
        self.created_at
    }

    /// The last activity recorded, which is at most [`Session::ACTIVITY_INTERVAL`] older than
    /// the last request.
    #[must_use]
    pub const fn last_seen_at(&self) -> OffsetDateTime {
        self.last_seen_at
    }

    /// Whether the session still logs the **Member** in at `now`.
    #[must_use]
    pub fn is_live(&self, now: OffsetDateTime) -> bool {
        now < self.created_at + Self::ABSOLUTE_LIFETIME
            && now < self.last_seen_at + Self::IDLE_LIMIT
    }

    /// Whether a request at `now` is far enough from the last recorded activity to be recorded.
    #[must_use]
    pub fn activity_is_due(&self, now: OffsetDateTime) -> bool {
        now >= self.last_seen_at + Self::ACTIVITY_INTERVAL
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
    const MEMBER: MemberId = MemberId::new(Uuid::from_u128(1));
    const KEY: SessionTokenHash = SessionTokenHash::new([7; 32]);

    fn seen(created_ago: Duration, last_seen_ago: Duration) -> Session {
        Session::from_storage(KEY, MEMBER, NOW - created_ago, NOW - last_seen_ago)
    }

    #[test]
    fn a_session_that_starts_keeps_its_key_and_its_member_and_was_last_seen_as_it_started() {
        let session = Session::start(KEY, MEMBER, NOW);

        assert_eq!(session.token_hash(), KEY);
        assert_eq!(session.member_id(), MEMBER);
        assert_eq!(session.created_at(), NOW);
        assert_eq!(session.last_seen_at(), NOW);
    }

    #[test]
    fn a_session_is_live_the_moment_it_starts() {
        assert!(Session::start(KEY, MEMBER, NOW).is_live(NOW));
    }

    #[test]
    fn a_session_is_live_just_short_of_30_days_idle() {
        let idle = Duration::days(30) - Duration::seconds(1);

        assert!(seen(idle, idle).is_live(NOW));
    }

    #[test]
    fn a_session_ends_after_30_days_idle() {
        assert!(!seen(Duration::days(30), Duration::days(30)).is_live(NOW));
    }

    #[test]
    fn an_active_session_is_live_just_short_of_90_days_after_it_started() {
        let age = Duration::days(90) - Duration::seconds(1);

        assert!(seen(age, Duration::ZERO).is_live(NOW));
    }

    #[test]
    fn a_session_ends_90_days_after_it_started_however_active() {
        assert!(!seen(Duration::days(90), Duration::ZERO).is_live(NOW));
    }

    #[test]
    fn activity_is_not_recorded_again_within_the_hour() {
        let last_seen = Duration::hours(1) - Duration::seconds(1);

        assert!(!seen(Duration::days(1), last_seen).activity_is_due(NOW));
    }

    #[test]
    fn activity_is_recorded_once_an_hour_has_passed() {
        assert!(seen(Duration::days(1), Duration::hours(1)).activity_is_due(NOW));
    }
}
