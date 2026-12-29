//! The use cases of the Comments feature and the port they need.

mod commenting_state;
#[cfg(test)]
pub(crate) mod fakes;
mod hide_comment;
mod ports;
mod remove_comment;
mod unhide_comment;
mod write_comment;

pub use commenting_state::{CommentingState, commenting_state};
pub use hide_comment::{HideCommentError, hide_comment};
pub use ports::{
    CommentRemoving, CommentRepository, CommentShownAgain, EarlierComment, NewComment, NotWritten,
    RemovedComment, ReplyPlace, SentTo, WriteStored, WrittenComment,
};
pub use remove_comment::{
    CommentRemoved, RemoveCommentError, remove_comment, remove_comment_with_replies,
};
pub use unhide_comment::{UnhideCommentError, unhide_comment};
pub use write_comment::{CommentWritten, WriteCommentError, WriteCommentRequest, write_comment};
