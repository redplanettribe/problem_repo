use time::OffsetDateTime;
use uuid::Uuid;

use crate::comments::{CommentText, NotAnswerable};
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::PostNumber;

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
    /// The **Comment** the **Reply** would hang under takes no more **Replies**.
    #[error("the Comment has as many Replies as it takes")]
    Full,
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

/// Where **Comments** are kept, those under a **Problem** and those under a **Solution** alike.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait CommentRepository {
    /// Writes `comment` where `sent_to` says, posted by the **Member** `posted_by`, in one step
    /// that locks the **Member**, then the **Post**, then the **Comments** answered by ascending
    /// number, the order every write on **Comments** takes. The checks run under those locks, in
    /// the order of [`NotWritten`], and the first that fails answers, with nothing written: a
    /// **Reply** is judged by [`AnsweredComment::judge`](crate::comments::AnsweredComment::judge) and hangs
    /// where [`AnsweredComment::hangs_under`](crate::comments::AnsweredComment::hangs_under) says. A number no
    /// **Comment** has names no **Post** either, so it answers [`NotWritten::NoComment`].
    ///
    /// Under the locks, two **Replies** at once cannot make one too many, and none is left with
    /// nothing above it by a removal at the same moment.
    async fn write(
        &self,
        comment: &NewComment,
        sent_to: SentTo,
        posted_by: MemberId,
    ) -> Result<Result<WrittenComment, NotWritten>, RepositoryError>;
}
