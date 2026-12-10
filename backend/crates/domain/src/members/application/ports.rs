use time::OffsetDateTime;

use crate::members::{
    EmailAddress, LoginAttempt, LoginAttemptTokenHash, LoginCode, Member, MemberId, Session,
    SessionTokenHash,
};

/// Storage failed. The adapter has already logged why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the repository failed")]
pub struct RepositoryError;

/// Where sessions are kept (ADR 0011).
///
/// The repository applies no rule: it hands back a session that has ended like any other, and
/// the use cases decide what that means.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait SessionRepository {
    /// Stores a session that has just started.
    async fn insert(&self, session: &Session) -> Result<(), RepositoryError>;

    /// The session keyed by `token_hash` and the **Member** it logs in, if there is one.
    async fn find(
        &self,
        token_hash: SessionTokenHash,
    ) -> Result<Option<(Session, Member)>, RepositoryError>;

    /// Moves the last activity of the session keyed by `token_hash` to `seen_at`.
    async fn record_activity(
        &self,
        token_hash: SessionTokenHash,
        seen_at: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// Deletes the session keyed by `token_hash` and answers it, or `None` when there was none.
    async fn delete(
        &self,
        token_hash: SessionTokenHash,
    ) -> Result<Option<Session>, RepositoryError>;

    /// Deletes every session that started at or before `started_at_or_before`, or was last
    /// seen at or before `last_seen_at_or_before`.
    async fn delete_ended(
        &self,
        started_at_or_before: OffsetDateTime,
        last_seen_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;
}

/// Which sent **Login codes** a cap counts (ADR 0015).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendsCounted<'a> {
    /// The codes sent to one address.
    ToAddress(&'a EmailAddress),
    /// The codes one client asked for; the client is named as the adapter groups it, an IPv4
    /// address or the /64 of an IPv6 address.
    FromClient(&'a str),
    /// Every code the site sent.
    AcrossTheSite,
}

/// Where login attempts and the record of every **Login code** sent are kept (ADR 0012,
/// ADR 0015).
///
/// The record of a sent code is kept apart from its attempt: an attempt is replaced or deleted
/// while its send must still count against the caps.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait LoginAttemptRepository {
    /// When the code that is `nth` from the latest was sent, among the `counted` codes sent
    /// after `after`; `None` when fewer than `nth` were sent since.
    async fn nth_latest_send(
        &self,
        counted: SendsCounted<'_>,
        after: OffsetDateTime,
        nth: u32,
    ) -> Result<Option<OffsetDateTime>, RepositoryError>;

    /// Stores `attempt` and records that its **Login code** was sent at `sent_at` because
    /// `client` asked, both or neither.
    async fn start(
        &self,
        attempt: &LoginAttempt,
        client: &str,
        sent_at: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// The attempt keyed by `token_hash`, if there is one. The repository applies no rule: it
    /// hands back an attempt whose **Login code** is void like any other.
    async fn find(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<LoginAttempt>, RepositoryError>;

    /// Takes one try from the attempt keyed by `token_hash` and answers how many are left, or
    /// `None` when there is no such attempt or it had none to take.
    ///
    /// It must be one atomic step, so that requests made at once cannot share a try.
    async fn spend_try(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<u32>, RepositoryError>;

    /// Deletes the attempt keyed by `token_hash`, so its **Login code** no longer works.
    ///
    /// Answers the address the deleted attempt was for, or `None` when there was none.
    async fn void(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<EmailAddress>, RepositoryError>;

    /// Deletes the record of every **Login code** sent at or before `sent_at_or_before`.
    async fn delete_sends(&self, sent_at_or_before: OffsetDateTime) -> Result<(), RepositoryError>;
}

/// Where **Members** and their **Logins** are kept (ADR 0012).
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait MemberRepository {
    /// The **Member** whose email **Login** is `address`, or `None` when the address belongs
    /// to no Member.
    async fn find_by_email_login(
        &self,
        address: &EmailAddress,
    ) -> Result<Option<MemberId>, RepositoryError>;
}

/// The **Login code** could not be handed over for delivery. The adapter has already logged
/// why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the Login code could not be sent")]
pub struct SenderError;

/// What carries a **Login code** to an address (ADR 0012).
///
/// Handing it over is all that is promised: a code sent to an address the mail provider
/// suppresses is silently not delivered (ADR 0016).
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait LoginCodeSender {
    /// Sends `code` to `address`.
    async fn send(&self, address: &EmailAddress, code: LoginCode) -> Result<(), SenderError>;
}
