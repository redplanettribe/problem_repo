//! The read queries of the Images feature.

use domain::images::{AVATAR_CHANGE_CAPS, IMAGE_UPLOAD_CAPS};
use domain::members::Member;
use domain::problems::{CapReached, PostingCaps};
use sqlx::PgPool;
use time::OffsetDateTime;

use super::upload_log::{UploadKind, judge_upload};

/// The cap on uploads that refuses one more **Image** from `member` at `now`, if one does: the
/// read of the poster's **Problem** says so before they pick a file. Another upload may still
/// fill a cap before theirs arrives, so the add's own judgement stays the backstop.
///
/// # Errors
///
/// The database's, when the log cannot be read.
pub async fn image_upload_cap_reached(
    pool: &PgPool,
    member: &Member,
    now: OffsetDateTime,
) -> Result<Option<CapReached>, sqlx::Error> {
    cap_reached(pool, IMAGE_UPLOAD_CAPS, UploadKind::Image, member, now).await
}

/// The cap on uploads that refuses one more change of **Avatar** from `member` at `now`, if one
/// does: the **Member's** own read says so, so `/perfil` hides the file control. The change's
/// own judgement stays the backstop, as for an **Image**.
///
/// # Errors
///
/// The database's, when the log cannot be read.
pub async fn avatar_change_cap_reached(
    pool: &PgPool,
    member: &Member,
    now: OffsetDateTime,
) -> Result<Option<CapReached>, sqlx::Error> {
    cap_reached(pool, AVATAR_CHANGE_CAPS, UploadKind::Avatar, member, now).await
}

async fn cap_reached(
    pool: &PgPool,
    caps: PostingCaps,
    kind: UploadKind,
    member: &Member,
    now: OffsetDateTime,
) -> Result<Option<CapReached>, sqlx::Error> {
    let caps = caps.in_force(member.consented_at(), now);
    let mut connection = pool.acquire().await?;
    let judged = judge_upload(&mut connection, kind, member.id(), &caps).await?;
    Ok(judged.err())
}
