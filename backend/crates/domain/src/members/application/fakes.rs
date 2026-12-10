//! Handwritten in-memory fakes of the ports, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{RepositoryError, SessionRepository};
use crate::members::{Member, MemberId, Session, SessionTokenHash, Username};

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
