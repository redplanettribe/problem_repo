//! The use cases of the Comments feature and the port they need.

mod commenting_state;
#[cfg(test)]
pub(crate) mod fakes;
mod ports;
mod write_comment;

pub use commenting_state::{CommentingState, commenting_state};
pub use ports::{
    CommentRepository, EarlierComment, NewComment, NotWritten, ReplyPlace, SentTo, WriteStored,
    WrittenComment,
};
pub use write_comment::{CommentWritten, WriteCommentError, WriteCommentRequest, write_comment};
