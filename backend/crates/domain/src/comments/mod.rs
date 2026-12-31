//! **Comments**: messages a **Member** writes under a **Problem** or a **Solution**, for anyone
//! to read (GLOSSARY.md).

pub mod application;
mod comment_text;
mod hiding;
mod limits;
mod removal;
mod reply;
mod text_piece;
mod thread_order;

pub use comment_text::{CommentText, CommentTextError};
pub use hiding::{CommentWithStates, NotHideable, NotShowable, Reach, ReplyState};
pub use limits::{COMMENT_CAPS, COMMENT_FORM_CAPS};
pub use removal::{CommentRemovalRecord, CommentToRecord, CommentWithReplies, LeftBehind};
pub use reply::{
    AnsweredComment, CommentState, NotAnswerable, REPLIES_PER_COMMENT_MAX, StoredComment,
};
pub use text_piece::{TextPiece, text_pieces};
pub use thread_order::ThreadOrder;
