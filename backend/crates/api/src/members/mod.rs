//! **Members**: people in the community who have logged in and picked a **Username**
//! (GLOSSARY.md). The first write feature, so it follows the write path in `ARCHITECTURE.md`:
//! a handler calls a use case of the `domain` crate with an adapter from `infrastructure`.
//!
//! What it re-exports is its surface. Another feature asks a handler for [`CurrentMember`] and
//! never reads a cookie or a session itself, and a feature that writes asks
//! [`PgMemberRepository`] whether the Member may. The Problems and the Solutions features,
//! each of which reads one list of a **Public page**, find the **Member** it is of with
//! [`public_page_member`].

mod cleanup;
mod consent;
mod http;
mod infrastructure;
mod operator;

pub use cleanup::clean_up;
pub use consent::CONSENT_VERSION;
pub use http::{
    CurrentMember, LOGIN_COOKIE, SESSION_COOKIE, avatar_serving_routes, login_cookie,
    public_page_member, routes, session_cookie,
};
pub use infrastructure::{
    BlockListKey, EmailToOperator, InvalidSesSettings, LoginToken, NoRandomness,
    PgLoginAttemptRepository, PgMemberRepository, PgSessionRepository, RecordingSender,
    SenderAdapter, SessionToken, insert_member,
};
pub use operator::{
    LeavesReapplied, LoginToUnblock, MemberCommandError, MemberToBlock, OperatorCommandError,
    ReapplyLeavesError, UnreadableMemberCommand, block_by_username, leave_by_username,
    list_departures, reapply_leaves, remove_avatar_by_username, remove_votes_by_username,
    send_operator_email_test, unblock_by_username, unblock_login_by_email,
};
