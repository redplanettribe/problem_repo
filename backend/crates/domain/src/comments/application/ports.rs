use time::OffsetDateTime;
use uuid::Uuid;

use crate::comments::{CommentText, NotAnswerable, NotHideable, NotShowable, Reach};
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::application::{CountedPosts, Voting};
use crate::problems::{
    CapReached, CapsInForce, Hiding, ListedRemoval, PostNumber, PostingCap, Remover,
};

/// What a **Comment** is sent to, which decides where it hangs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentTo {
    /// A **Post** of either kind: the **Comment** goes directly under it.
    Post(PostNumber),
    /// The **Comment** with this number, which may be a **Reply** itself: what is written is a
    /// **Reply**, on the same **Post**.
    Comment(i64),
}

/// A **Comment** to be written, a **Reply** included. Its number is storage's to give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewComment {
    pub id: Uuid,
    pub text: CommentText,
    pub written_at: OffsetDateTime,
}

/// Where a **Reply** was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplyPlace {
    /// The number of the **Comment** it hangs under, never a **Reply's**.
    pub hangs_under: i64,
    /// The number it was sent to: the same one, or that of a **Reply** under it.
    pub sent_to: i64,
}

/// A **Comment** as it was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrittenComment {
    /// Its public number (ADR 0029).
    pub number: i64,
    /// The **Post** it is under.
    pub post: PostNumber,
    /// Where it hangs when it is a **Reply**, or `None` directly under the **Post**.
    pub reply: Option<ReplyPlace>,
}

/// A **Comment** storage has just stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteStored {
    pub comment: WrittenComment,
    /// The site-wide cap it filled, if it filled one: commenting is closed after it until the
    /// window rolls over.
    pub fills_site_cap: Option<PostingCap>,
}

/// The **Comment** a **Member** already wrote with the same text in the same place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EarlierComment {
    /// The one there. The [`ReplyPlace::sent_to`] of a **Reply** is the number the repeat was sent
    /// to, since which one the first was sent to is not kept.
    pub comment: WrittenComment,
    pub written_at: OffsetDateTime,
}

/// Why a **Comment** was not written, as storage found the site. Nothing was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NotWritten {
    /// The **Member** left the site while writing.
    #[error("the Member left the site")]
    NoMember,
    /// No **Post** of the kind has the number.
    #[error("no Post of the kind has the number")]
    NoPost,
    /// The **Post** is **Hidden**. Only the **Member** who posted it may be told so: to anyone
    /// else it is no **Post**.
    #[error("the Post is Hidden")]
    HiddenPost,
    /// No **Comment** has the number answered, as when it was **Removed**.
    #[error("no Comment has the number answered")]
    NoComment,
    /// The **Comment** answered is **Hidden**, or the one the **Reply** would hang under is.
    #[error("the Comment answered is Hidden")]
    HiddenComment,
    /// The **Member** already wrote the same text in the same place, directly under the **Post** or
    /// under the one **Comment**, and it is still there.
    #[error("the Member already wrote this Comment there")]
    AlreadyWritten(EarlierComment),
    /// The **Comment** the **Reply** would hang under takes no more **Replies**.
    #[error("the Comment has as many Replies as it takes")]
    Full,
    /// A cap of the whole site or of the **Member** is reached (ADR 0019).
    #[error("a cap on commenting is reached")]
    CapReached(CapReached),
}

impl From<NotAnswerable> for NotWritten {
    fn from(refused: NotAnswerable) -> Self {
        match refused {
            NotAnswerable::NoComment => Self::NoComment,
            NotAnswerable::Hidden => Self::HiddenComment,
            NotAnswerable::Full => Self::Full,
        }
    }
}

/// What became of an edit handed to [`CommentRepository::edit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentEditing {
    /// The text was written over the one stored, and the **Comment** marked edited.
    Edited,
    /// Nothing was written: the text is exactly the one stored.
    Unchanged,
    /// Nothing was written: what was typed breaks a rule, which the caller knows.
    Refused,
    /// Nothing was written: the **Comment** is **Hidden**.
    Hidden,
    /// Nothing was written: the **Post** it is under is **Hidden**.
    HiddenPost,
    /// Nothing was written: no **Comment** the **Member** posted has the number.
    NoComment,
    /// Nothing was written: the **Member** left the site while editing.
    NoMember,
}

/// What went with a **Comment** that was removed, and what stayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemovedComment {
    /// How many **Replies** were removed with it.
    pub replies: u64,
    /// How many **Reports** went, about it and about those **Replies**.
    pub reports: u64,
    /// Whether a placeholder stays in its place, since it had **Replies** that stay.
    pub leaves_placeholder: bool,
}

/// What became of a removal handed to [`CommentRepository::remove`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentRemoving {
    /// The **Comment** was removed.
    Removed(RemovedComment),
    /// Nothing changed: the **Member** removing already removed it, and its record still names
    /// them.
    AlreadyRemoved,
    /// Nothing changed: no **Comment** this remover may remove has the number.
    NoComment,
    /// Nothing changed: the **Member** left the site while removing.
    NoMember,
}

/// A **Comment** that was shown again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentShownAgain {
    /// What had been recorded when it was **Hidden**.
    pub hiding: Hiding,
    /// How many **Replies** were shown again with it.
    pub replies: u64,
}

/// Where **Comments** are kept, those under a **Problem** and those under a **Solution** alike.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait CommentRepository {
    /// Writes `comment` where `sent_to` says, posted by the **Member** `posted_by`, in one step
    /// that locks the **Member**, then the **Post**, then the **Comments** answered by ascending
    /// number, the order every write on **Comments** takes. The checks run under those locks, in
    /// the order of [`NotWritten`], and the first that fails answers, with nothing written. A
    /// **Reply** is judged by [`AnsweredComment::judge_open`](crate::comments::AnsweredComment::judge_open)
    /// before the repeat is looked for and by
    /// [`AnsweredComment::judge`](crate::comments::AnsweredComment::judge) after it, so that the last
    /// **Reply** a **Comment** takes, sent twice, is a repeat and not one too many. It hangs where
    /// [`AnsweredComment::hangs_under`](crate::comments::AnsweredComment::hangs_under) says. A number
    /// no **Comment** has names no **Post** either, so it answers [`NotWritten::NoComment`].
    ///
    /// A text is compared as stored, with the latest of the **Member's** in the same place that is
    /// still there, a **Hidden** one included. `caps` then judge one more against what
    /// [`Self::counted_comments`] answers.
    ///
    /// Under the locks, two **Replies** at once cannot make one too many, and none is left with
    /// nothing above it by a removal at the same moment. Two **Comments** of one **Member** at once
    /// run one after the other, so the second meets the first as a repeat and in their caps; those
    /// of other **Members** may step over a site-wide cap together, the overshoot ADR 0019 accepts.
    async fn write(
        &self,
        comment: &NewComment,
        sent_to: SentTo,
        posted_by: MemberId,
        caps: &CapsInForce,
    ) -> Result<Result<WriteStored, NotWritten>, RepositoryError>;

    /// Writes `text` over that of the **Comment** numbered `number`, and marks it edited at
    /// `edited_at`, in one step that takes the locks of [`Self::write`] in their order. No earlier
    /// version is kept (ADR 0022).
    ///
    /// `text` is `None` when what was typed breaks a rule. The checks run in this order, and the
    /// first that fails answers, with nothing written: the **Member** `edited_by` posted it; its
    /// **Post** is not **Hidden**; it is not **Hidden** itself, whether or not the one above it is;
    /// there is a `text`; and it is not the one stored. No cap counts it, and no other **Comment**
    /// is compared with it.
    async fn edit(
        &self,
        number: i64,
        edited_by: MemberId,
        text: Option<&CommentText>,
        edited_at: OffsetDateTime,
    ) -> Result<CommentEditing, RepositoryError>;

    /// Removes the **Comment** numbered `number`, if `remover` may remove it, at `removed_at` and as
    /// far as `reach` says, in one step that takes the locks of [`Self::write`] in their order.
    /// The **Votes** on each one removed and the **Reports** about it go, a record of each is stored, as
    /// [`CommentRemovalRecord::new`](crate::comments::CommentRemovalRecord::new) builds it, and
    /// [`CommentWithReplies::after_removing`](crate::comments::CommentWithReplies::after_removing)
    /// says which rows go, which stays as a placeholder and whose **Votes** go.
    ///
    /// A **Member** may remove only a **Comment** they posted, **Hidden** or not and whether or not
    /// its **Post** is; a number whose record still names them answers
    /// [`CommentRemoving::AlreadyRemoved`]. A maintainer may remove any, posted by a **Member** or by
    /// nobody. A placeholder is no **Comment** to either.
    ///
    /// Under the locks, a **Reply** written at the same moment is either there, and stays with
    /// something above it, or refused.
    async fn remove(
        &self,
        number: i64,
        remover: Remover,
        reach: Reach,
        removed_at: OffsetDateTime,
    ) -> Result<CommentRemoving, RepositoryError>;

    /// Removes the **Comment** that `removal` names again, alone, after a restored backup brought it
    /// back, as [`Self::remove`] does for a maintainer, its record holding the listed date and
    /// reason; and answers whether it was there. A number a record already holds is left as it is,
    /// and one no **Comment** has writes nothing.
    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError>;

    /// Keeps every number up to `number` taken, so that no new **Comment** is given one of them. The
    /// numbers already given past it stay as they are.
    async fn keep_numbers_taken_through(&self, number: i64) -> Result<(), RepositoryError>;

    /// Clears who posted it from the record of every **Removed** **Comment** written before
    /// `written_before`.
    async fn forget_posters_before(
        &self,
        written_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// Records `hiding` on the **Comment** numbered `number` and on the **Replies** that
    /// [`CommentWithStates::replies_to_hide`](crate::comments::CommentWithStates::replies_to_hide) says,
    /// each of these marked as **Hidden** together with it, and answers how many those are. One
    /// step, under the locks of [`Self::write`] but the **Member's**, since it names nobody, so that a **Reply** written at the same moment is
    /// either there or refused. The **Post** may be **Hidden** itself.
    async fn hide(
        &self,
        number: i64,
        reach: Reach,
        hiding: &Hiding,
    ) -> Result<Result<u64, NotHideable>, RepositoryError>;

    /// Clears what was recorded when the **Comment** numbered `number` was **Hidden**, and on the
    /// **Replies** that
    /// [`CommentWithStates::replies_to_show`](crate::comments::CommentWithStates::replies_to_show) says, in
    /// one step under the same locks. A **Reply** left **Hidden** under it is from then on **Hidden**
    /// for its own reason, no longer together with it.
    async fn unhide(
        &self,
        number: i64,
        reach: Reach,
    ) -> Result<Result<CommentShownAgain, NotShowable>, RepositoryError>;

    /// When each **Comment** written after `after` was written, across the site and by the
    /// **Member** `member_id`: **Replies**, those under **Posts** of both kinds, **Hidden** ones and
    /// the records of **Removed** ones included. It is what the caps on commenting count, read
    /// outside a write, so it locks nothing.
    async fn counted_comments(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError>;
}

/// Where the **Votes** on **Comments** are kept, a **Reply** being one. A **Comment** is named by its
/// public number (ADR 0029).
///
/// Casting and withdrawing are one step each, which acts only on a **Comment** anyone can read: it
/// has a text, it is not **Hidden** and its **Post** is not. Anything else answers
/// [`Voting::NotFound`], even to the **Member** it is **posted by**. What is above a **Reply** is not
/// asked: one in view under the line of a **Hidden** **Comment** or under a placeholder takes
/// **Votes**.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait CommentVoteRepository {
    /// Stores a **Vote** by the **Member** `member_id` on the **Comment** numbered `number`, cast
    /// at `cast_at`, unless they already hold one, which is left as it was.
    ///
    /// It takes the locks of [`CommentRepository::write`] in their order, of the **Comments** that
    /// one alone, so that a **Vote** cast while its **Comment** is removed is either there before
    /// the removal or refused: a placeholder keeps the row, so no reference would refuse it.
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        cast_at: OffsetDateTime,
    ) -> Result<Voting<()>, RepositoryError>;

    /// Deletes the **Vote** of the **Member** `member_id` on the **Comment** numbered `number`, if
    /// they hold one. It needs no lock, since it leaves nothing behind.
    async fn withdraw(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Voting<()>, RepositoryError>;

    /// Deletes every **Vote** on a placeholder. [`CommentRepository::remove`] leaves none there, so
    /// what it finds was left by the release before **Votes** on **Comments**, after a rollback.
    async fn delete_on_placeholders(&self) -> Result<(), RepositoryError>;
}
