//! **Comments**: messages a **Member** writes under a **Problem** or a **Solution**, for anyone
//! to read (GLOSSARY.md).

mod comment_text;
mod text_piece;

pub use comment_text::{CommentText, CommentTextError};
pub use text_piece::{TextPiece, text_pieces};
