//! **Comments**: messages a **Member** writes under a **Problem** or a **Solution**, for anyone
//! to read (GLOSSARY.md).

pub mod application;
mod comment_text;
mod reply;
mod text_piece;

pub use comment_text::{CommentText, CommentTextError};
pub use reply::{
    AnsweredComment, CommentState, NotAnswerable, REPLIES_PER_COMMENT_MAX, StoredComment,
};
pub use text_piece::{TextPiece, text_pieces};
