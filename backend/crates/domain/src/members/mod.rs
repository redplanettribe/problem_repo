//! **Members**: people in the community who have logged in and picked a **Username**
//! (GLOSSARY.md).

mod member;
mod username;

pub use member::{Member, MemberId};
pub use username::{Username, UsernameError};
