//! Whether one more **Solution**, or one more statement that one addresses a **Problem**, fits a
//! **Member's** caps, as the first step of proposing and the block before it ask, outside the
//! write that asks again.

use time::OffsetDateTime;

use super::ports::SolutionRepository;
use crate::members::Member;
use crate::members::application::RepositoryError;
use crate::problems::{CapReached, PostingCaps, StoredPosts};
use crate::solutions::ADDRESS_STATEMENT_CAPS;

/// Whether the caps on posting a **Solution** let `member` post one more at `now`.
pub(super) async fn one_more_post_fits<S: SolutionRepository>(
    solutions: &S,
    member: &Member,
    now: OffsetDateTime,
) -> Result<Result<(), CapReached>, RepositoryError> {
    let caps = PostingCaps::POSTS.in_force(member.consented_at(), now);
    let counted = solutions
        .counted_posts(member.id(), caps.counted_after())
        .await?;
    Ok(caps.judge(counted.stored()).map(|_| ()))
}

/// Whether the cap on statements lets `member` say at `now` that one more **Solution** addresses
/// a **Problem**.
pub(super) async fn one_more_statement_fits<S: SolutionRepository>(
    solutions: &S,
    member: &Member,
    now: OffsetDateTime,
) -> Result<Result<(), CapReached>, RepositoryError> {
    let caps = ADDRESS_STATEMENT_CAPS.in_force(member.consented_at(), now);
    let by_the_member = solutions
        .counted_statements(member.id(), caps.counted_after())
        .await?;
    // No cap on statements reads what the whole site said.
    let judged = caps.judge(StoredPosts {
        across_the_site: &[],
        by_the_member: &by_the_member,
    });
    Ok(judged.map(|_| ()))
}
