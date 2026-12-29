//! The use cases of the Members feature and the ports they need.
//!
//! A use case is a function generic over its ports that is handed the current time, so it
//! knows nothing of cookies, HTTP or the clock.

mod accept_privacy_notice;
mod authenticate;
mod avatar_object;
mod become_member;
mod block_member;
mod block_member_hiding_posts;
mod cancel_pending_login;
mod delete_ended_sessions;
mod delete_expired_login_attempts;
mod delete_old_send_records;
// Other features' use cases ask `may_write`, so their tests stand up these Members too.
#[cfg(test)]
pub(crate) mod fakes;
mod forget_old_departures;
mod leave_the_site;
mod lift_lapsed_blocks;
mod log_in_with_code;
mod log_out;
mod may_write;
mod ports;
mod reapply_leave;
mod remove_avatar;
mod send_login_code;
mod set_avatar;
mod start_session;
mod unblock_login;
mod unblock_member;

pub use accept_privacy_notice::{
    AcceptPrivacyNoticeError, ConsentRequest, PrivacyNoticeAccepted, accept_privacy_notice,
};
pub use authenticate::authenticate;
pub use become_member::{BecameMember, BecomeMemberError, MembershipRequest, become_member};
pub use block_member::{BlockMemberError, block_member};
pub use block_member_hiding_posts::{BlockRecorded, block_member_hiding_posts};
pub use cancel_pending_login::cancel_pending_login;
pub use delete_ended_sessions::delete_ended_sessions;
pub use delete_expired_login_attempts::delete_expired_login_attempts;
pub use delete_old_send_records::delete_old_send_records;
pub use forget_old_departures::forget_old_departures;
pub use leave_the_site::leave_the_site;
pub use lift_lapsed_blocks::lift_lapsed_blocks;
pub use log_in_with_code::{CodeCheck, CodeChecked, log_in_with_code};
pub use log_out::log_out;
pub use may_write::may_write;
pub use ports::{
    AvatarReplaced, AvatarRepository, ErasedMember, HiddenWithBlock, LoginAttemptRepository,
    LoginCodeSender, MemberCreation, MemberRepository, NotSet, OperatorEmail, OperatorEmailSender,
    RepositoryError, SenderError, SendsCounted, SessionRepository,
};
pub use reapply_leave::reapply_leave;
pub use remove_avatar::remove_avatar;
pub use send_login_code::{LoginCodeRequest, LoginCodeSent, SendLoginCodeError, send_login_code};
pub use set_avatar::{AvatarSet, SetAvatarError, SetAvatarRequest, set_avatar};
pub use start_session::start_session;
pub use unblock_login::{UnblockLoginError, unblock_login};
pub use unblock_member::{UnblockMemberError, unblock_member};
