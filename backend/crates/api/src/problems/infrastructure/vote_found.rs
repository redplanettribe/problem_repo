//! What the adapters that keep the **Votes** on **Problems** and on **Solutions** share: what
//! their statements answer. Each writes its own SQL, since sqlx's macros take literal SQL alone.

use domain::members::application::RepositoryError;
use domain::problems::application::Voting;

use super::storage::failed;

/// What a write's statement found: the title of the post, or name for a **Solution**, when
/// anyone can see it, and whether the **Member** is still on the site.
pub struct VoteFound {
    pub title: Option<String>,
    pub member_exists: bool,
}

impl VoteFound {
    /// What became of the **Vote**, the post named from its title by `post`.
    pub fn voting<P>(self, post: impl FnOnce(String) -> P) -> Voting<P> {
        if !self.member_exists {
            return Voting::NoMember;
        }
        self.title
            .map_or(Voting::NotFound, |title| Voting::Done(post(title)))
    }
}

/// What became of a cast whose statement failed with `error`: the **Member** left the site, or
/// the post was removed, between the statement's read and its insert, which then broke the
/// reference named `to_the_member` or `to_the_post`.
pub fn cast_failed<P>(
    error: sqlx::Error,
    to_the_member: &str,
    to_the_post: &str,
) -> Result<Voting<P>, RepositoryError> {
    let broken = error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::constraint);
    if broken == Some(to_the_member) {
        Ok(Voting::NoMember)
    } else if broken == Some(to_the_post) {
        Ok(Voting::NotFound)
    } else {
        Err(failed("cast the Vote")(error))
    }
}
