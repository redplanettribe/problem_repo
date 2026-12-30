//! The use cases of the Comments feature and the ports they need.

mod cast_vote;
mod commenting_state;
mod delete_votes_on_placeholders;
mod edit_comment;
#[cfg(test)]
pub(crate) mod fakes;
mod forget_old_posters;
mod hide_comment;
mod ports;
mod reapply_removals;
mod remove_comment;
mod unhide_comment;
mod withdraw_vote;
mod write_comment;

pub use cast_vote::cast_vote;
pub use commenting_state::{CommentingState, commenting_state};
pub use delete_votes_on_placeholders::delete_votes_on_placeholders;
pub use edit_comment::{CommentEdited, EditCommentError, EditCommentRequest, edit_comment};
pub use forget_old_posters::forget_old_posters;
pub use hide_comment::{HideCommentError, hide_comment};
pub use ports::{
    CommentEditing, CommentRemoving, CommentRepository, CommentShownAgain, CommentVoteRepository,
    EarlierComment, NewComment, NotWritten, RemovedComment, ReplyPlace, SentTo, WriteStored,
    WrittenComment,
};
pub use reapply_removals::reapply_removals;
pub use remove_comment::{
    CommentRemoved, RemoveCommentError, remove_comment, remove_comment_with_replies,
};
pub use unhide_comment::{UnhideCommentError, unhide_comment};
pub use withdraw_vote::withdraw_vote;
pub use write_comment::{CommentWritten, WriteCommentError, WriteCommentRequest, write_comment};
