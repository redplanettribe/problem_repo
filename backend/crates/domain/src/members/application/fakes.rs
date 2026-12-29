//! Handwritten in-memory fakes of the ports, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::ports::{
    AvatarReplaced, AvatarRepository, ErasedMember, HiddenWithBlock, LoginAttemptRepository,
    LoginCodeSender, MemberCreation, MemberRepository, NotSet, OperatorEmail, OperatorEmailSender,
    RepositoryError, SenderError, SendsCounted, SessionRepository,
};
use crate::members::{
    AvatarKey, Block, CommentsOnLeaving, Departure, EmailAddress, LoginAttempt,
    LoginAttemptTokenHash, LoginCode, LoginCodeHash, Member, MemberId, Session, SessionTokenHash,
    Username,
};
use crate::problems::{CapsInForce, Hiding, PostKind, StoredPosts};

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

/// What is stored of a **Login code**; no other call of `code_hash` with a different `seed`
/// answers it.
pub const fn code_hash(seed: u8) -> LoginCodeHash {
    LoginCodeHash::new([seed; 32])
}

/// The **Pending login** keyed by `attempt_key(seed)`: the address `name@correo.com`, proven
/// at `verified_at` with a code sent a minute before, and no **Member** yet.
pub fn pending_login(seed: u8, name: &str, verified_at: OffsetDateTime) -> LoginAttempt {
    let sent_at = verified_at - Duration::minutes(1);
    let attempt = LoginAttempt::start(attempt_key(seed), address(name), code_hash(seed), sent_at);
    LoginAttempt::from_storage(
        attempt.token_hash(),
        attempt.address().clone(),
        attempt.code_hash(),
        attempt.tries_left() - 1,
        attempt.code_expires_at(),
        Some(LoginAttempt::hold_ends(verified_at)),
    )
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
            attempt.hold_expires_at(),
        )
        .leading_to(attempt.destination());
        Ok(Some(tries_left))
    }

    async fn hold_as_pending_login(
        &self,
        token_hash: LoginAttemptTokenHash,
        _verified_at: OffsetDateTime,
        hold_expires_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        self.working()?;
        let mut attempts = self.attempts.borrow_mut();
        let Some(attempt) = attempts
            .iter_mut()
            .find(|attempt| attempt.token_hash() == token_hash)
            .filter(|attempt| attempt.hold_expires_at().is_none())
        else {
            return Ok(false);
        };
        *attempt = LoginAttempt::from_storage(
            token_hash,
            attempt.address().clone(),
            attempt.code_hash(),
            attempt.tries_left(),
            attempt.code_expires_at(),
            Some(hold_expires_at),
        )
        .leading_to(attempt.destination());
        Ok(true)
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

    async fn delete_expired(
        &self,
        expired_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.working()?;
        self.attempts
            .borrow_mut()
            .retain(|attempt| !attempt.has_expired(expired_at_or_before));
        Ok(())
    }

    async fn delete_sends(&self, sent_at_or_before: OffsetDateTime) -> Result<(), RepositoryError> {
        self.working()?;
        self.sends
            .borrow_mut()
            .retain(|send| send.sent_at > sent_at_or_before);
        Ok(())
    }
}

/// The **Members** and their email **Logins**, kept in memory, with what creating a Member
/// writes beside them, the session it starts and the **Pending login** it deletes, the record
/// of the Members who left and the block list. It can be told to fail.
///
/// The block list is kept by address, as no key is at hand; what it promises, a list that
/// holds no address, is the Postgres adapter's to keep.
#[derive(Default)]
pub struct InMemoryMembers {
    members: RefCell<Vec<Member>>,
    logins: RefCell<Vec<(EmailAddress, MemberId)>>,
    blocks: RefCell<Vec<(EmailAddress, Block)>>,
    listed_blocks: RefCell<Vec<(EmailAddress, Block)>>,
    posts: RefCell<Vec<(PostKind, MemberId, Option<Hiding>)>>,
    comments: RefCell<Vec<(MemberId, Option<Hiding>)>>,
    retired_usernames: RefCell<Vec<String>>,
    sessions: RefCell<Vec<Session>>,
    departures: RefCell<Vec<Departure>>,
    deleted_pending_logins: RefCell<Vec<LoginAttemptTokenHash>>,
    failing: Cell<bool>,
    failing_to_create: Cell<bool>,
    winner_of_the_race: RefCell<Option<(EmailAddress, Member)>>,
    pending_login_is_lost: Cell<bool>,
    avatars: RefCell<Vec<(MemberId, AvatarKey)>>,
    failing_to_set_avatar: Cell<bool>,
    /// Who changed their **Avatar**, `None` once they left, and when.
    avatar_uploads: RefCell<Vec<(Option<MemberId>, OffsetDateTime)>>,
    /// When each **Image** across the site was uploaded, which the site-wide caps count too.
    image_uploads: RefCell<Vec<OffsetDateTime>>,
}

impl InMemoryMembers {
    /// Keeps `member`, with `address` as their email **Login**.
    pub fn with_login(self, address: &EmailAddress, member: &Member) -> Self {
        self.members.borrow_mut().push(member.clone());
        self.logins
            .borrow_mut()
            .push((address.clone(), member.id()));
        self
    }

    /// Records `block` on the **Login** `address`, which [`Self::with_login`] kept.
    pub fn with_block(self, address: &EmailAddress, block: Block) -> Self {
        self.blocks.borrow_mut().push((address.clone(), block));
        self
    }

    /// The block recorded on each **Login** that has one, by its address, in the order the
    /// Logins were kept.
    pub fn blocks_by_login(&self) -> Vec<(EmailAddress, Block)> {
        let blocks = self.blocks.borrow();
        self.logins
            .borrow()
            .iter()
            .filter_map(|(address, _)| {
                let (_, block) = blocks.iter().find(|(blocked, _)| blocked == address)?;
                Some((address.clone(), *block))
            })
            .collect()
    }

    /// Gives the **Member** `member_id` the **Avatar** `key`.
    pub fn with_avatar(self, member_id: MemberId, key: AvatarKey) -> Self {
        self.avatars.borrow_mut().push((member_id, key));
        self
    }

    /// Makes only [`AvatarRepository::set_avatar`] fail, as a row that cannot be written.
    pub fn fail_to_set_avatar(&self) {
        self.failing_to_set_avatar.set(true);
    }

    /// The key of the **Avatar** of each **Member** who has one, in the order they were set.
    pub fn avatars(&self) -> Vec<(MemberId, AvatarKey)> {
        self.avatars.borrow().clone()
    }

    /// Logs a change of **Avatar** by `member`, or by a **Member** who left, at each of `at`.
    pub fn with_avatar_uploads(
        self,
        member: Option<MemberId>,
        at: impl IntoIterator<Item = OffsetDateTime>,
    ) -> Self {
        self.avatar_uploads
            .borrow_mut()
            .extend(at.into_iter().map(|at| (member, at)));
        self
    }

    /// Logs an upload of an **Image** at each of `at`, whoever sent it.
    pub fn with_image_uploads(self, at: impl IntoIterator<Item = OffsetDateTime>) -> Self {
        self.image_uploads.borrow_mut().extend(at);
        self
    }

    /// Who changed their **Avatar** each time the log holds, and when.
    pub fn avatar_uploads(&self) -> Vec<(Option<MemberId>, OffsetDateTime)> {
        self.avatar_uploads.borrow().clone()
    }

    /// Keeps a post of `kind` by `member_id`, **Hidden** with `hiding` or shown.
    pub fn with_post(self, kind: PostKind, member_id: MemberId, hiding: Option<Hiding>) -> Self {
        self.posts.borrow_mut().push((kind, member_id, hiding));
        self
    }

    /// The kind of each post kept, who posted it and what hid it, if anything, in the order
    /// they were kept.
    pub fn posts(&self) -> Vec<(PostKind, MemberId, Option<Hiding>)> {
        self.posts.borrow().clone()
    }

    /// Keeps a **Comment** by `member_id`, **Hidden** with `hiding` or shown.
    pub fn with_comment(self, member_id: MemberId, hiding: Option<Hiding>) -> Self {
        self.comments.borrow_mut().push((member_id, hiding));
        self
    }

    /// Who posted each **Comment** kept and what hid it, if anything, in the order they were
    /// kept.
    pub fn comments(&self) -> Vec<(MemberId, Option<Hiding>)> {
        self.comments.borrow().clone()
    }

    /// Keeps `block` on the block list for the **Login** `address`, as when someone left the
    /// site while it was **Blocked**.
    pub fn with_listed_block(self, address: &EmailAddress, block: Block) -> Self {
        self.listed_blocks
            .borrow_mut()
            .push((address.clone(), block));
        self
    }

    /// The block list, by address, in the order the entries were listed.
    pub fn listed_blocks(&self) -> Vec<(EmailAddress, Block)> {
        self.listed_blocks.borrow().clone()
    }

    /// Lists `block` for `address`, in place of any entry it had.
    fn list_block(&self, address: &EmailAddress, block: Block) {
        let mut listed = self.listed_blocks.borrow_mut();
        listed.retain(|(listed, _)| listed != address);
        listed.push((address.clone(), block));
    }

    /// Takes the block list's entry for `address` off it, and answers its block.
    fn take_listed_block(&self, address: &EmailAddress) -> Option<Block> {
        let mut listed = self.listed_blocks.borrow_mut();
        let index = listed.iter().position(|(listed, _)| listed == address)?;
        Some(listed.remove(index).1)
    }

    /// The addresses of the **Logins** of the **Member** `member_id`.
    fn logins_of(&self, member_id: MemberId) -> Vec<EmailAddress> {
        self.logins
            .borrow()
            .iter()
            .filter(|(_, login_of)| *login_of == member_id)
            .map(|(address, _)| address.clone())
            .collect()
    }

    /// Keeps `folded` as the **Username** of a Member who left the site.
    pub fn with_retired_username(self, folded: &str) -> Self {
        self.retired_usernames.borrow_mut().push(folded.to_owned());
        self
    }

    /// Keeps `session`, as creating its **Member** would have started it.
    pub fn with_session(self, session: Session) -> Self {
        self.sessions.borrow_mut().push(session);
        self
    }

    /// Keeps `departure` as storage would hand it back.
    pub fn with_departure(self, departure: Departure) -> Self {
        self.departures.borrow_mut().push(departure);
        self
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Makes creating a **Member** fail, while the reads still work.
    pub fn fail_to_create(&self) {
        self.failing_to_create.set(true);
    }

    /// Makes `member` appear, with `address` as their **Login**, between the next creation's
    /// reads and its write: another browser with a **Pending login** for the address finishes
    /// first.
    pub fn let_another_browser_finish_first(&self, address: &EmailAddress, member: &Member) {
        *self.winner_of_the_race.borrow_mut() = Some((address.clone(), member.clone()));
    }

    /// Makes the **Pending login** of the next creation be gone by the time it is deleted, as
    /// when "Cancelar" is pressed at that moment.
    pub fn lose_the_pending_login(&self) {
        self.pending_login_is_lost.set(true);
    }

    /// Every **Member** kept, in the order they were stored.
    pub fn members(&self) -> Vec<Member> {
        self.members.borrow().clone()
    }

    /// The sessions that creating a **Member** started.
    pub fn sessions(&self) -> Vec<Session> {
        self.sessions.borrow().clone()
    }

    /// The record of every departure kept, in the order they were recorded.
    pub fn departures(&self) -> Vec<Departure> {
        self.departures.borrow().clone()
    }

    /// The folded form of every retired **Username**, in the order they were retired.
    pub fn retired_usernames(&self) -> Vec<String> {
        self.retired_usernames.borrow().clone()
    }

    /// The keys of the **Pending logins** that creating a **Member** deleted.
    pub fn deleted_pending_logins(&self) -> Vec<LoginAttemptTokenHash> {
        self.deleted_pending_logins.borrow().clone()
    }

    fn working(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }

    /// Erases the **Member** `member_id` with their **Login**, their sessions and their
    /// **Avatar**, and their **Comments** when they chose so, lists each block in force at `departed_at`, retires their **Username**, and
    /// answers what was erased, if there was such a Member.
    fn erase_what_is_kept_of(
        &self,
        member_id: MemberId,
        comments: CommentsOnLeaving,
        departed_at: OffsetDateTime,
    ) -> Option<ErasedMember> {
        let mut members = self.members.borrow_mut();
        let index = members.iter().position(|member| member.id() == member_id)?;
        let member = members.remove(index);
        let logins = self.logins_of(member_id);
        let mut blocks = self.blocks.borrow_mut();
        for (address, block) in blocks.iter() {
            if logins.contains(address) && block.is_in_force_at(departed_at) {
                self.list_block(address, *block);
            }
        }
        blocks.retain(|(address, _)| !logins.contains(address));
        drop(blocks);
        self.logins
            .borrow_mut()
            .retain(|(_, login_of)| *login_of != member_id);
        self.sessions
            .borrow_mut()
            .retain(|session| session.member_id() != member_id);
        let folded = member.username().folded().to_owned();
        let mut retired = self.retired_usernames.borrow_mut();
        if !retired.contains(&folded) {
            retired.push(folded);
        }
        if comments.are_removed() {
            self.comments
                .borrow_mut()
                .retain(|(poster, _)| *poster != member_id);
        }
        for upload in self.avatar_uploads.borrow_mut().iter_mut() {
            if upload.0 == Some(member_id) {
                upload.0 = None;
            }
        }
        Some(ErasedMember {
            avatar: self.take_avatar(member_id),
        })
    }

    /// Clears the **Avatar** of the **Member** `member_id` and answers its key.
    fn take_avatar(&self, member_id: MemberId) -> Option<AvatarKey> {
        let mut avatars = self.avatars.borrow_mut();
        let index = avatars.iter().position(|(owner, _)| *owner == member_id)?;
        Some(avatars.remove(index).1)
    }

    fn username_is_free(&self, username: &Username) -> bool {
        let taken = self
            .members
            .borrow()
            .iter()
            .any(|member| member.username() == username);
        let retired = self
            .retired_usernames
            .borrow()
            .iter()
            .any(|retired| retired == username.folded());
        !taken && !retired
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

    async fn create(
        &self,
        member: &Member,
        address: &EmailAddress,
        session: &Session,
        pending_login: LoginAttemptTokenHash,
    ) -> Result<MemberCreation, RepositoryError> {
        self.working()?;
        if self.failing_to_create.get() {
            return Err(RepositoryError);
        }
        if let Some((login, winner)) = self.winner_of_the_race.take() {
            self.members.borrow_mut().push(winner.clone());
            self.logins.borrow_mut().push((login, winner.id()));
        }
        let is_a_login = self
            .logins
            .borrow()
            .iter()
            .any(|(login, _)| login == address);
        if is_a_login || !self.username_is_free(member.username()) {
            return Ok(MemberCreation::Refused);
        }
        if self.pending_login_is_lost.get() {
            return Ok(MemberCreation::NoPendingLogin);
        }
        self.members.borrow_mut().push(member.clone());
        self.logins
            .borrow_mut()
            .push((address.clone(), member.id()));
        self.sessions.borrow_mut().push(session.clone());
        self.deleted_pending_logins.borrow_mut().push(pending_login);
        if let Some(block) = self.take_listed_block(address)
            && block.is_in_force_at(member.consented_at())
        {
            self.blocks.borrow_mut().push((address.clone(), block));
        }
        Ok(MemberCreation::Created)
    }

    async fn record_consent(
        &self,
        member_id: MemberId,
        consent_version: u32,
        consented_at: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.working()?;
        for member in self.members.borrow_mut().iter_mut() {
            if member.id() == member_id {
                *member = Member::from_storage(
                    member_id,
                    member.username().clone(),
                    consent_version,
                    consented_at,
                );
            }
        }
        Ok(())
    }

    async fn erase(
        &self,
        member_id: MemberId,
        comments: CommentsOnLeaving,
        departed_at: OffsetDateTime,
    ) -> Result<Option<ErasedMember>, RepositoryError> {
        self.working()?;
        let Some(erased) = self.erase_what_is_kept_of(member_id, comments, departed_at) else {
            return Ok(None);
        };
        self.departures
            .borrow_mut()
            .push(Departure::record(member_id, comments, departed_at));
        Ok(Some(erased))
    }

    async fn erase_again(
        &self,
        member_id: MemberId,
        comments: CommentsOnLeaving,
        departed_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError> {
        self.working()?;
        let erased = self
            .erase_what_is_kept_of(member_id, comments, departed_at)
            .is_some();
        let mut departures = self.departures.borrow_mut();
        if !departures
            .iter()
            .any(|departure| departure.member_id() == Some(member_id))
        {
            departures.push(Departure::record(member_id, comments, departed_at));
        }
        Ok(erased)
    }

    async fn clear_departed_member_ids(
        &self,
        departed_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.working()?;
        for departure in self.departures.borrow_mut().iter_mut() {
            if departure.departed_at() <= departed_at_or_before {
                *departure = departure.without_member_id();
            }
        }
        Ok(())
    }

    async fn delete_departures(
        &self,
        departed_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.working()?;
        self.departures
            .borrow_mut()
            .retain(|departure| departure.departed_at() > departed_at_or_before);
        Ok(())
    }

    async fn block(&self, member_id: MemberId, block: &Block) -> Result<bool, RepositoryError> {
        self.working()?;
        let logins = self.logins_of(member_id);
        let mut blocks = self.blocks.borrow_mut();
        blocks.retain(|(address, _)| !logins.contains(address));
        blocks.extend(logins.iter().map(|address| (address.clone(), *block)));
        Ok(!logins.is_empty())
    }

    async fn block_hiding_posts(
        &self,
        member_id: MemberId,
        block: &Block,
        hiding: &Hiding,
    ) -> Result<Option<HiddenWithBlock>, RepositoryError> {
        if !self.block(member_id, block).await? {
            return Ok(None);
        }
        let mut hidden = HiddenWithBlock {
            problems: 0,
            solutions: 0,
            comments: 0,
        };
        for (kind, _, kept) in self
            .posts
            .borrow_mut()
            .iter_mut()
            .filter(|(_, posted_by, kept)| *posted_by == member_id && kept.is_none())
        {
            *kept = Some(hiding.clone());
            match kind {
                PostKind::Problem => hidden.problems += 1,
                PostKind::Solution => hidden.solutions += 1,
            }
        }
        for (_, kept) in self
            .comments
            .borrow_mut()
            .iter_mut()
            .filter(|(posted_by, kept)| *posted_by == member_id && kept.is_none())
        {
            *kept = Some(hiding.clone());
            hidden.comments += 1;
        }
        Ok(Some(hidden))
    }

    async fn unblock(&self, member_id: MemberId) -> Result<bool, RepositoryError> {
        self.working()?;
        let logins = self.logins_of(member_id);
        let mut blocks = self.blocks.borrow_mut();
        let before = blocks.len();
        blocks.retain(|(address, _)| !logins.contains(address));
        Ok(blocks.len() < before)
    }

    async fn blocks(&self, member_id: MemberId) -> Result<Vec<Block>, RepositoryError> {
        self.working()?;
        let logins = self.logins_of(member_id);
        let blocks = self.blocks.borrow();
        Ok(blocks
            .iter()
            .filter(|(address, _)| logins.contains(address))
            .map(|(_, block)| *block)
            .collect())
    }

    async fn lift_blocks(&self, until_at_or_before: OffsetDateTime) -> Result<(), RepositoryError> {
        self.working()?;
        self.blocks
            .borrow_mut()
            .retain(|(_, block)| block.until() > until_at_or_before);
        Ok(())
    }

    async fn unlist_block(&self, address: &EmailAddress) -> Result<bool, RepositoryError> {
        self.working()?;
        Ok(self.take_listed_block(address).is_some())
    }

    async fn delete_listed_blocks(
        &self,
        until_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.working()?;
        self.listed_blocks
            .borrow_mut()
            .retain(|(_, block)| block.until() > until_at_or_before);
        Ok(())
    }
}

impl AvatarRepository for InMemoryMembers {
    async fn set_avatar(
        &self,
        member_id: MemberId,
        key: &AvatarKey,
        set_at: OffsetDateTime,
        caps: &CapsInForce,
    ) -> Result<Result<AvatarReplaced, NotSet>, RepositoryError> {
        self.working()?;
        if self.failing_to_set_avatar.get() {
            return Err(RepositoryError);
        }
        if !self
            .members
            .borrow()
            .iter()
            .any(|member| member.id() == member_id)
        {
            return Ok(Err(NotSet::NoMember));
        }
        let after = caps.counted_after();
        let avatar_uploads = self.avatar_uploads.borrow();
        let counted = avatar_uploads.iter().filter(|(_, at)| *at > after);
        let across_the_site: Vec<_> = counted
            .clone()
            .map(|(_, at)| *at)
            .chain(self.image_uploads.borrow().iter().copied())
            .filter(|at| *at > after)
            .collect();
        let by_the_member: Vec<_> = counted
            .filter(|(by, _)| *by == Some(member_id))
            .map(|(_, at)| *at)
            .collect();
        drop(avatar_uploads);
        let fills_site_cap = match caps.judge(StoredPosts {
            across_the_site: &across_the_site,
            by_the_member: &by_the_member,
        }) {
            Ok(fills_site_cap) => fills_site_cap,
            Err(reached) => return Ok(Err(NotSet::CapReached(reached))),
        };
        let previous = self.take_avatar(member_id);
        self.avatars.borrow_mut().push((member_id, key.clone()));
        self.avatar_uploads
            .borrow_mut()
            .push((Some(member_id), set_at));
        Ok(Ok(AvatarReplaced {
            previous,
            fills_site_cap,
        }))
    }

    async fn remove_avatar(
        &self,
        member_id: MemberId,
    ) -> Result<Option<AvatarKey>, RepositoryError> {
        self.working()?;
        Ok(self.take_avatar(member_id))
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

/// A sender that keeps what the **Operator** was told. It can be told to fail.
#[derive(Default)]
pub struct InMemoryOperator {
    told: RefCell<Vec<OperatorEmail>>,
    failing: Cell<bool>,
}

impl InMemoryOperator {
    /// Makes every later email fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every email sent to the Operator, oldest first.
    pub fn told(&self) -> Vec<OperatorEmail> {
        self.told.borrow().clone()
    }
}

impl OperatorEmailSender for InMemoryOperator {
    async fn tell_operator(&self, email: &OperatorEmail) -> Result<(), SenderError> {
        if self.failing.get() {
            return Err(SenderError);
        }
        self.told.borrow_mut().push(email.clone());
        Ok(())
    }
}
