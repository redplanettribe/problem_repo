use time::OffsetDateTime;

use crate::members::{
    AvatarKey, Block, CommentsOnLeaving, EmailAddress, LoginAttempt, LoginAttemptTokenHash,
    LoginCode, Member, MemberId, Session, SessionTokenHash,
};
use crate::problems::{CapReached, CapsInForce, Hiding, PostKind, PostingCap};
use crate::reports::{Report, ReportCap, Reported};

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

    /// Holds the attempt keyed by `token_hash` as a **Pending login** from `verified_at`
    /// until `hold_expires_at`, and answers whether it did: `false` when there is no such
    /// attempt or its code was verified before.
    ///
    /// It must be one atomic step, so that a code verified twice at once is held once.
    async fn hold_as_pending_login(
        &self,
        token_hash: LoginAttemptTokenHash,
        verified_at: OffsetDateTime,
        hold_expires_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError>;

    /// Deletes the attempt keyed by `token_hash`, **Pending login** or not, so its
    /// **Login code** no longer works.
    ///
    /// Answers the address the deleted attempt was for, or `None` when there was none.
    async fn void(
        &self,
        token_hash: LoginAttemptTokenHash,
    ) -> Result<Option<EmailAddress>, RepositoryError>;

    /// Deletes every attempt that had expired at `expired_at_or_before`: one whose code ran
    /// out of time unverified, and a **Pending login** whose hold ended.
    async fn delete_expired(
        &self,
        expired_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// Deletes the record of every **Login code** sent at or before `sent_at_or_before`.
    async fn delete_sends(&self, sent_at_or_before: OffsetDateTime) -> Result<(), RepositoryError>;
}

/// How much of what a **Member** posted was hidden with their block; what was already
/// **Hidden** is not counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HiddenWithBlock {
    /// How many **Problems**.
    pub problems: u64,
    /// How many **Solutions**.
    pub solutions: u64,
    /// How many **Comments**, **Replies** included.
    pub comments: u64,
}

/// What became of storing a new **Member**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberCreation {
    /// The **Member** exists and is logged in; their **Pending login** is gone.
    Created,
    /// Nothing was stored: the **Username** is a **Member**'s or is retired, on its folded
    /// form, or the address already is a **Member**'s **Login**.
    Refused,
    /// Nothing was stored: the **Pending login** was deleted meanwhile, by "Cancelar" or by
    /// the cleanup.
    NoPendingLogin,
}

/// A **Member** erased as they left the site: what of theirs is kept outside the database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErasedMember {
    /// The key of the **Avatar** they had, whose object nothing points at any more.
    pub avatar: Option<AvatarKey>,
}

/// Where **Members** and their **Logins** are kept (ADR 0012), and the record of those who
/// left (ADR 0017).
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

    /// Stores `member` with `address` as their email **Login**, starts `session` for them and
    /// deletes the **Pending login** keyed by `pending_login`, all of it or nothing: when the
    /// Pending login is no longer there to delete, nothing is stored either.
    ///
    /// The **Username** is unique on its folded form among **Members** and the retired ones
    /// (ADR 0013), and an address is the **Login** of one **Member**; storage holds both, so
    /// two people who ask at once cannot both be answered [`MemberCreation::Created`].
    ///
    /// When the block list holds `address`, because someone left the site while it was
    /// **Blocked**, the entry is deleted in the same step, and the new **Login** starts
    /// Blocked with its reason and date unless the block lapsed by the moment the Member
    /// consented (ADR 0020).
    async fn create(
        &self,
        member: &Member,
        address: &EmailAddress,
        session: &Session,
        pending_login: LoginAttemptTokenHash,
    ) -> Result<MemberCreation, RepositoryError>;

    /// Records that the **Member** `member_id` consented at `consented_at` to the
    /// **Privacy notice** at `consent_version`, in place of the consent they gave before
    /// (ADR 0014). When there is no such Member, as when they left the site a moment ago,
    /// nothing changes.
    async fn record_consent(
        &self,
        member_id: MemberId,
        consent_version: u32,
        consented_at: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// Erases the **Member** `member_id`, who leaves the site at `departed_at`, and answers
    /// whether there was such a Member; when there was none, nothing changes (ADR 0017).
    ///
    /// All of it or nothing, and deleted, not marked: the Member with their consent, their
    /// **Logins**, every session of theirs on every device, and every login attempt,
    /// **Pending login** and record of a sent **Login code** for the address of their email
    /// Login. The folded form of their **Username** joins the retired ones, which nobody may
    /// take again, and the departure is recorded with the id and the time.
    ///
    /// Each **Problem** and each **Solution** they posted stays, **posted by** nobody, and so
    /// does each statement of theirs that a Solution **addresses** a Problem, said by nobody;
    /// their **Votes**, their checks of **Repositories** and their log of statements go.
    ///
    /// Each of their **Logins** that is **Blocked** at `departed_at` joins the block list with
    /// the block's reason and date, kept so that it names no address and no **Member**
    /// (ADR 0020): someone who comes back through it is Blocked again.
    ///
    /// Their **Comments** stay too, posted by nobody, or, when `comments` says so, every one is
    /// **Removed** in the same step, **Hidden** ones and those under a **Hidden** Post included,
    /// and leaves what a removal leaves (ADR 0022). The departure is recorded with that choice.
    ///
    /// Their **Avatar** goes with their row; the [`ErasedMember`] answered names its key, so
    /// that its object is deleted once the erasure is stored.
    async fn erase(
        &self,
        member_id: MemberId,
        comments: CommentsOnLeaving,
        departed_at: OffsetDateTime,
    ) -> Result<Option<ErasedMember>, RepositoryError>;

    /// Erases again the **Member** `member_id`, who left the site at `departed_at` and whom a
    /// restored database backup brought back, and answers whether they were back (ADR 0017).
    ///
    /// All of it or nothing. What is erased, retired and listed is what [`Self::erase`]
    /// erases, retires and lists, and a Login already on the block list is listed again with
    /// the block the backup held. The departure is recorded with the id and the time unless one is already
    /// kept for that id, and it is recorded whether or not the Member was back, so doing
    /// this twice changes nothing more.
    async fn erase_again(
        &self,
        member_id: MemberId,
        comments: CommentsOnLeaving,
        departed_at: OffsetDateTime,
    ) -> Result<bool, RepositoryError>;

    /// Clears the id from the record of every departure at or before `departed_at_or_before`.
    async fn clear_departed_member_ids(
        &self,
        departed_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// Deletes the record of every departure at or before `departed_at_or_before`.
    async fn delete_departures(
        &self,
        departed_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// Records `block` on every **Login** of the **Member** `member_id`, in place of any
    /// block recorded before, and answers whether the Member has a Login; when they have
    /// none, as when they left the site a moment ago, nothing changes (ADR 0020).
    async fn block(&self, member_id: MemberId, block: &Block) -> Result<bool, RepositoryError>;

    /// Records `block` as [`Self::block`] does and, in the same step, `hiding` on every
    /// **Problem**, every **Solution** and every **Comment** the **Member** `member_id` posted
    /// that is not **Hidden** yet; one already Hidden keeps what was recorded then. What the
    /// Member said that other people's Solutions address stays, and so do the **Replies** other
    /// Members wrote under their Comments. Answers how many of each it hid, or `None`
    /// when the Member has no Login, and then nothing changes. Either all of it happens or
    /// none of it.
    async fn block_hiding_posts(
        &self,
        member_id: MemberId,
        block: &Block,
        hiding: &Hiding,
    ) -> Result<Option<HiddenWithBlock>, RepositoryError>;

    /// Clears the block of every **Login** of the **Member** `member_id`, and answers
    /// whether one of them was **Blocked**, lapsed or not.
    async fn unblock(&self, member_id: MemberId) -> Result<bool, RepositoryError>;

    /// The block recorded on each **Login** of the **Member** `member_id` that has one,
    /// lapsed or not: the repository applies no rule.
    async fn blocks(&self, member_id: MemberId) -> Result<Vec<Block>, RepositoryError>;

    /// Clears every block that lapses at or before `until_at_or_before`.
    async fn lift_blocks(&self, until_at_or_before: OffsetDateTime) -> Result<(), RepositoryError>;

    /// Deletes the block list's entry for the email **Login** `address`, of someone who left
    /// the site while **Blocked**, and answers whether there was one, lapsed or not.
    async fn unlist_block(&self, address: &EmailAddress) -> Result<bool, RepositoryError>;

    /// Deletes every entry of the block list whose block lapses at or before
    /// `until_at_or_before`.
    async fn delete_listed_blocks(
        &self,
        until_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;
}

/// An **Avatar** set on a **Member's** row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarReplaced {
    /// The key of the **Avatar** it replaced, whose object nothing points at any more.
    pub previous: Option<AvatarKey>,
    /// The site-wide cap its upload filled, if it filled one.
    pub fills_site_cap: Option<PostingCap>,
}

/// Why an **Avatar** was not set. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSet {
    /// The **Member** is no longer there, as when they left the site a moment ago.
    NoMember,
    /// A cap of the whole site or of the **Member** on uploads is reached, with the wait until
    /// one more fits.
    CapReached(CapReached),
}

/// Where a **Member's** **Avatar** is kept: a key on their row, with the log of uploads the
/// caps count (spec #281, "The tables"). Its object is the store's.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait AvatarRepository {
    /// Sets `key` as the **Avatar** of the **Member** `member_id`, in place of the one they had,
    /// and logs the upload at `set_at`, in one step that locks the Member, so two changes at
    /// once cannot step over their cap. First `caps` judge one more upload at `set_at` against
    /// the log, where the whole site counts every kind of upload, those of **Members** who
    /// left included, and the Member counts their **Avatar** changes.
    ///
    /// Answers the key it replaced and the site-wide cap the upload fills, if it fills one,
    /// as [`CapsInForce::judge`] names it.
    async fn set_avatar(
        &self,
        member_id: MemberId,
        key: &AvatarKey,
        set_at: OffsetDateTime,
        caps: &CapsInForce,
    ) -> Result<Result<AvatarReplaced, NotSet>, RepositoryError>;

    /// Clears the **Avatar** of the **Member** `member_id` and answers its key, or `None` when
    /// they had none, or are no Member, and nothing changed. The upload log keeps its row, so
    /// a removed **Avatar** still counts toward the caps.
    async fn remove_avatar(
        &self,
        member_id: MemberId,
    ) -> Result<Option<AvatarKey>, RepositoryError>;
}

/// An email, a **Login code** or one to the **Operator**, could not be handed over for
/// delivery. The adapter has already logged why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the email could not be sent")]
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

/// What the site tells the **Operator** by email (spec #202). It names the message and carries
/// its facts; the adapter writes the Spanish subject, body and `Reply-To` from them, as it
/// writes the **Login code** email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperatorEmail {
    /// The fixed message `backend operator email-test` sends, which proves the route to the
    /// Operator's mailbox before anything else uses it.
    Test,
    /// A **Report** was stored about `reported`, a post of either kind or a **Comment**. The
    /// Operator's answer goes to the reporter's address, when they gave one.
    Report {
        report: Report,
        /// Its addresses are absolute, so the Operator opens them from their mail program.
        /// Boxed, as it is much larger than what the other emails carry.
        reported: Box<Reported>,
        /// The site-wide cap this **Report** fills, if it fills one: the emails stop after it
        /// until the window rolls over, so this one warns the Operator, once.
        fills_site_cap: Option<ReportCap>,
    },
    /// The post of `kind` numbered `number` filled the site-wide posting `cap` (ADR 0019):
    /// nobody can post another of the kind until the window rolls over, so the Operator is
    /// told, once. The other kind is counted apart and stays open.
    PostingCapFilled {
        kind: PostKind,
        number: i64,
        cap: PostingCap,
    },
    /// An upload filled the site-wide upload `cap`, which **Images** and **Avatars** share
    /// (spec #281, "Caps"): nobody can upload another picture until the window rolls over,
    /// while posting stays open, so the Operator is told, once.
    UploadCapFilled { cap: PostingCap },
    /// The **Comment** numbered `number`, which may be a **Reply**, filled the site-wide `cap` on
    /// writing them, under **Posts** of both kinds together (ADR 0019): nobody can write another
    /// until the window rolls over, while posting stays open, so the Operator is told, once.
    CommentingCapFilled { number: i64, cap: PostingCap },
}

/// What carries an email to the **Operator's** mailbox: the one route a **Report** and the
/// cap warnings take (spec #202). It is implemented by the adapters of [`LoginCodeSender`],
/// which also know the address it comes from and the Operator's.
///
/// A caller logs nothing more and fails nothing when it gets [`SenderError`]: what caused the
/// email has happened whether or not the Operator hears of it. Only the command that tests
/// the route reports the failure.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait OperatorEmailSender {
    /// Sends `email` to the Operator.
    async fn tell_operator(&self, email: &OperatorEmail) -> Result<(), SenderError>;
}
