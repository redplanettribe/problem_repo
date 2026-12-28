//! Where a **Reply** hangs and when one may be written (ADR 0029).

/// The most **Replies** one **Comment** may have under it, **Hidden** ones counted, so that
/// showing them again never passes it.
pub const REPLIES_PER_COMMENT_MAX: usize = 100;

/// What the row of a **Comment** is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentState {
    /// Anyone can see it.
    Shown,
    /// It is **Hidden**.
    Hidden,
    /// It was **Removed** and had **Replies**: only its place in the thread is left (ADR 0022).
    Placeholder,
}

/// A **Comment** or a placeholder, as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoredComment {
    /// Its public number, one sequence for the whole site (ADR 0029).
    pub number: i64,
    pub state: CommentState,
}

/// The **Comment** a **Reply** is sent to, which may be a **Reply** itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answered {
    /// The one with the number the **Reply** was sent to.
    pub comment: StoredComment,
    /// The one above it, when it is a **Reply** itself.
    pub above: Option<StoredComment>,
}

/// Why a **Comment** takes no **Reply**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotAnswerable {
    /// The number is a placeholder's, which is no **Comment** any more.
    NoComment,
    /// The **Comment** answered is **Hidden**, or the one the **Reply** would hang under is.
    Hidden,
    /// The one it would hang under has [`REPLIES_PER_COMMENT_MAX`] **Replies**.
    Full,
}

impl Answered {
    /// The number of the **Comment** a **Reply** to this one hangs under: this one's, or that of
    /// the one above it when this is a **Reply** itself, so there is one level of **Replies**.
    #[must_use]
    pub const fn hangs_under(&self) -> i64 {
        match self.above {
            Some(above) => above.number,
            None => self.comment.number,
        }
    }

    /// Whether a **Reply** to this one may be written, when the **Comment** it would hang under
    /// has `replies` **Replies**, **Hidden** ones counted. The one place the rule is written.
    ///
    /// Under a placeholder it may, through a **Reply** that remains there.
    ///
    /// # Errors
    ///
    /// [`NotAnswerable`], in the order of its variants.
    pub const fn judge(&self, replies: usize) -> Result<(), NotAnswerable> {
        if matches!(self.comment.state, CommentState::Placeholder) {
            return Err(NotAnswerable::NoComment);
        }
        if self.is_hidden() {
            return Err(NotAnswerable::Hidden);
        }
        if replies >= REPLIES_PER_COMMENT_MAX {
            return Err(NotAnswerable::Full);
        }
        Ok(())
    }

    /// Whether this one or the one above it is **Hidden**.
    const fn is_hidden(&self) -> bool {
        matches!(self.comment.state, CommentState::Hidden)
            || matches!(
                self.above,
                Some(StoredComment {
                    state: CommentState::Hidden,
                    ..
                })
            )
    }
}
