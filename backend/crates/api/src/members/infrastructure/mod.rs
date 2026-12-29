//! The adapters: the Postgres repositories, the tokens the cookies carry, the senders of a
//! **Login code** and of the email to the **Operator**, the writes that store and erase a
//! **Member**, the keyed hash of the block list, where a new **Avatar's** key comes from, and
//! the read queries.
//!
//! Nothing here imports from `http`, the feature's or the shared one, and nothing here derives
//! `serde` or `utoipa` traits.

mod avatar_key;
mod block_list;
mod login_attempt_repository;
mod login_email;
mod login_token;
mod member_erasure;
mod member_repository;
mod member_store;
mod operator_email;
mod queries;
mod secret_token;
mod sender;
mod ses;
mod session_repository;
mod session_token;

use domain::members::application::RepositoryError;

pub use avatar_key::new_avatar_key;
pub use block_list::BlockListKey;
pub use login_attempt_repository::PgLoginAttemptRepository;
pub use login_token::{LoginToken, issue_login_code};
pub use member_repository::PgMemberRepository;
pub use member_store::insert_member;
pub use queries::{
    ListedDeparture, NamedMember, avatar_is_held, avatar_of, departures_that_hold_a_member_id,
    login_email, member_named, member_with_username,
};
pub use secret_token::NoRandomness;
pub use sender::{EmailToOperator, RecordingSender, SenderAdapter};
pub use ses::InvalidSesSettings;
pub use session_repository::PgSessionRepository;
pub use session_token::SessionToken;

/// The issuer of a **Login** that is an email address (ADR 0012); its subject is the address.
const EMAIL_ISSUER: &str = "email";

/// Logs why storage failed, since the use case is told only that it did.
fn failed(action: &'static str) -> impl FnOnce(sqlx::Error) -> RepositoryError {
    move |error| {
        tracing::error!(%error, "cannot {action}");
        RepositoryError
    }
}
