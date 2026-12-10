//! Handwritten in-memory fakes of the ports, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{
    LoginAttemptRepository, LoginCodeSender, MemberRepository, RepositoryError, SenderError,
    SendsCounted, SessionRepository,
};
use crate::members::{
    EmailAddress, LoginAttempt, LoginAttemptTokenHash, LoginCode, Member, MemberId, Session,
    SessionTokenHash, Username,
};

/// The moment the tests call "now".
pub const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

/// A session key no other call of `key` with a different `seed` answers.
pub const fn key(seed: u8) -> SessionTokenHash {
    SessionTokenHash::new([seed; 32])
}

/// The **Member** with the id `id`, who consented at [`NOW`].
pub fn member(id: u128, username: &str) -> Member {
    Member::from_storage(
        MemberId::new(Uuid::from_u128(id)),
        Username::from_storage(username.to_owned()),
        1,
        NOW,
    )
}

/// Sessions and the **Members** they log in, kept in memory. It can be told to fail.
#[derive(Default)]
pub struct InMemorySessions {
    members: RefCell<Vec<Member>>,
    sessions: RefCell<Vec<Session>>,
    failing: Cell<bool>,
}

impl InMemorySessions {
    /// Keeps `member`, so a session of theirs can be found.
    pub fn with_member(self, member: &Member) -> Self {
        self.members.borrow_mut().push(member.clone());
        self
    }

    /// Keeps `session` as storage would hand it back.
    pub fn with_session(self, session: Session) -> Self {
        self.sessions.borrow_mut().push(session);
        self
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// The session kept under `token_hash`.
    pub fn session(&self, token_hash: SessionTokenHash) -> Option<Session> {
        self.sessions
            .borrow()
            .iter()
            .find(|session| session.token_hash() == token_hash)
            .cloned()
    }

    /// The keys of every session kept, in the order they were stored.
    pub fn keys(&self) -> Vec<SessionTokenHash> {
        self.sessions
            .borrow()
            .iter()
            .map(Session::token_hash)
            .collect()
    }

    fn working(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }
}

impl SessionRepository for InMemorySessions {
    async fn insert(&self, session: &Session) -> Result<(), RepositoryError> {
        self.working()?;
        self.sessions.borrow_mut().push(session.clone());
        Ok(())
    }

    async fn find(
        &self,
        token_hash: SessionTokenHash,
    ) -> Result<Option<(Session, Member)>, RepositoryError> {
        self.working()?;
        let Some(session) = self.session(token_hash) else {
            return Ok(None);
        };
        let members = self.members.borrow();
        let member = members
            .iter()
            .find(|member| member.id() == session.member_id())
            .ok_or(RepositoryError)?;
        Ok(Some((session, member.clone())))
    }

    async fn record_activity(
        &self,
        token_hash: SessionTokenHash,
        seen_at: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.working()?;
        for session in self.sessions.borrow_mut().iter_mut() {
            if session.token_hash() == token_hash {
                *session = Session::from_storage(
                    token_hash,
                    session.member_id(),
                    session.created_at(),
                    seen_at,
                );
            }
        }
        Ok(())
    }

    async fn delete(
        &self,
        token_hash: SessionTokenHash,
    ) -> Result<Option<Session>, RepositoryError> {
        self.working()?;
        let deleted = self.session(token_hash);
        self.sessions
            .borrow_mut()
            .retain(|session| session.token_hash() != token_hash);
        Ok(deleted)
    }

    async fn delete_ended(
        &self,
        started_at_or_before: OffsetDateTime,
        last_seen_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.working()?;
        self.sessions.borrow_mut().retain(|session| {
            session.created_at() > started_at_or_before
                && session.last_seen_at() > last_seen_at_or_before
        });
        Ok(())
    }
}

/// A login attempt key no other call of `attempt_key` with a different `seed` answers.
pub const fn attempt_key(seed: u8) -> LoginAttemptTokenHash {
    LoginAttemptTokenHash::new([seed; 32])
}

/// The address `name@correo.com`.
pub fn address(name: &str) -> EmailAddress {
    EmailAddress::from_storage(format!("{name}@correo.com"))
}

/// The record that a **Login code** was sent.
struct SendRecord {
    address: EmailAddress,
    client: String,
    sent_at: OffsetDateTime,
}

/// Login attempts and the record of the **Login codes** sent, kept in memory. It can be told
/// to fail.
#[derive(Default)]
pub struct InMemoryLoginAttempts {
    attempts: RefCell<Vec<LoginAttempt>>,
    sends: RefCell<Vec<SendRecord>>,
    failing: Cell<bool>,
}

impl InMemoryLoginAttempts {
    /// Keeps the record of a code sent to `address` at `sent_at` because `client` asked.
    pub fn with_send(self, address: &EmailAddress, client: &str, sent_at: OffsetDateTime) -> Self {
        self.sends.borrow_mut().push(SendRecord {
            address: address.clone(),
            client: client.to_owned(),
            sent_at,
        });
        self
    }

    /// Keeps `attempt` as storage would hand it back.
    pub fn with_attempt(self, attempt: LoginAttempt) -> Self {
        self.attempts.borrow_mut().push(attempt);
        self
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// The attempt kept under `token_hash`.
    pub fn attempt(&self, token_hash: LoginAttemptTokenHash) -> Option<LoginAttempt> {
        self.attempts
            .borrow()
            .iter()
            .find(|attempt| attempt.token_hash() == token_hash)
            .cloned()
    }

    /// The keys of every attempt kept, in the order they were stored.
    pub fn keys(&self) -> Vec<LoginAttemptTokenHash> {
        self.attempts
            .borrow()
            .iter()
            .map(LoginAttempt::token_hash)
            .collect()
    }

    /// When each code on record was sent, in the order they were recorded.
    pub fn send_times(&self) -> Vec<OffsetDateTime> {
        self.sends
            .borrow()
            .iter()
            .map(|send| send.sent_at)
            .collect()
    }

    fn working(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }
}

impl LoginAttemptRepository for InMemoryLoginAttempts {
    async fn nth_latest_send(
        &self,
        counted: SendsCounted<'_>,
        after: OffsetDateTime,
        nth: u32,
    ) -> Result<Option<OffsetDateTime>, RepositoryError> {
        self.working()?;
        let mut times: Vec<OffsetDateTime> = self
            .sends
            .borrow()
            .iter()
            .filter(|send| match counted {
                SendsCounted::ToAddress(address) => send.address == *address,
                SendsCounted::FromClient(client) => send.client == client,
                SendsCounted::AcrossTheSite => true,
            })
            .map(|send| send.sent_at)
            .filter(|sent_at| *sent_at > after)
            .collect();
        times.sort_unstable_by(|earlier, later| later.cmp(earlier));
        let index = usize::try_from(nth).map_err(|_| RepositoryError)?;
        Ok(index
            .checked_sub(1)
            .and_then(|index| times.get(index).copied()))
    }

    async fn start(
        &self,
        attempt: &LoginAttempt,
        client: &str,
        sent_at: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.working()?;
        self.attempts.borrow_mut().push(attempt.clone());
        self.sends.borrow_mut().push(SendRecord {
            address: attempt.address().clone(),
            client: client.to_owned(),
            sent_at,
        });
        Ok(())
    }

    async fn find(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<LoginAttempt>, RepositoryError> {
        self.working()?;
        Ok(self.attempt(token_hash))
    }

    async fn spend_try(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<u32>, RepositoryError> {
        self.working()?;
        let mut attempts = self.attempts.borrow_mut();
        let Some(attempt) = attempts
            .iter_mut()
            .find(|attempt| attempt.token_hash() == token_hash)
        else {
            return Ok(None);
        };
        let Some(tries_left) = attempt.tries_left().checked_sub(1) else {
            return Ok(None);
        };
        *attempt = LoginAttempt::from_storage(
            token_hash,
            attempt.address().clone(),
            attempt.code_hash(),
            tries_left,
            attempt.code_expires_at(),
        );
        Ok(Some(tries_left))
    }

    async fn void(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<EmailAddress>, RepositoryError> {
        self.working()?;
        let voided = self.attempt(token_hash);
        self.attempts
            .borrow_mut()
            .retain(|kept| kept.token_hash() != token_hash);
        Ok(voided.map(|voided| voided.address().clone()))
    }

    async fn delete_sends(&self, sent_at_or_before: OffsetDateTime) -> Result<(), RepositoryError> {
        self.working()?;
        self.sends
            .borrow_mut()
            .retain(|send| send.sent_at > sent_at_or_before);
        Ok(())
    }
}

/// The email **Logins** of **Members**, kept in memory. It can be told to fail.
#[derive(Default)]
pub struct InMemoryMembers {
    logins: RefCell<Vec<(EmailAddress, MemberId)>>,
    failing: Cell<bool>,
}

impl InMemoryMembers {
    /// Keeps `address` as the email **Login** of `member`.
    pub fn with_login(self, address: &EmailAddress, member: &Member) -> Self {
        self.logins
            .borrow_mut()
            .push((address.clone(), member.id()));
        self
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    fn working(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }
}

impl MemberRepository for InMemoryMembers {
    async fn find_by_email_login(
        &self,
        address: &EmailAddress,
    ) -> Result<Option<MemberId>, RepositoryError> {
        self.working()?;
        let logins = self.logins.borrow();
        let login = logins.iter().find(|(login, _)| login == address);
        Ok(login.map(|(_, member_id)| *member_id))
    }
}

/// A sender that keeps what it was asked to send. It can be told to fail.
#[derive(Default)]
pub struct InMemorySender {
    sent: RefCell<Vec<(EmailAddress, String)>>,
    failing: Cell<bool>,
}

impl InMemorySender {
    /// Makes every later send fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every address a code was sent to with the code's digits, in the order they were sent.
    pub fn sent(&self) -> Vec<(EmailAddress, String)> {
        self.sent.borrow().clone()
    }
}

impl LoginCodeSender for InMemorySender {
    async fn send(&self, address: &EmailAddress, code: LoginCode) -> Result<(), SenderError> {
        if self.failing.get() {
            return Err(SenderError);
        }
        self.sent
            .borrow_mut()
            .push((address.clone(), code.to_string()));
        Ok(())
    }
}
