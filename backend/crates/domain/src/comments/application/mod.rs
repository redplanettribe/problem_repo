//! The use cases of the Comments feature and the port they need.

#[cfg(test)]
pub(crate) mod fakes;
mod ports;
mod write_comment;

pub use ports::{CommentRepository, NewComment, NotWritten, ReplyPlace, SentTo, WrittenComment};
pub use write_comment::{WriteCommentError, WriteCommentRequest, write_comment};
