//! Whether one more **Solution**, one more statement that one addresses a **Problem**, or one more
//! check of a **Repository** fits a **Member's** caps, as the first step of proposing asks
//! of the first two, and what the site says before it of all three, outside the write that asks
//! again.

use time::OffsetDateTime;

use super::ports::{RepositoryCheckRepository, SolutionRepository};
use crate::members::Member;
use crate::members::application::RepositoryError;
use crate::problems::{CapReached, PostingCaps, StoredPosts, Wait};
use crate::solutions::{ADDRESS_STATEMENT_CAPS, REPOSITORY_CHECK_CAPS};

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

/// Whether the cap on checks lets `member` ask for one more at `now`, and if not the wait until it
/// does.
pub(super) async fn one_more_check_fits<C: RepositoryCheckRepository>(
    checks: &C,
    member: &Member,
    now: OffsetDateTime,
) -> Result<Result<(), Wait>, RepositoryError> {
    let caps = REPOSITORY_CHECK_CAPS.in_force(member.consented_at(), now);
    let by_the_member = checks
        .counted_checks(member.id(), caps.counted_after())
        .await?;
    // No cap on checks reads what the whole site asked for.
    let judged = caps.judge(StoredPosts {
        across_the_site: &[],
        by_the_member: &by_the_member,
    });
    Ok(judged.map(|_| ()).map_err(|reached| reached.wait()))
}
