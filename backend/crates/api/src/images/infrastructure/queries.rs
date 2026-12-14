//! The read queries of the Images feature.

use domain::images::IMAGE_UPLOAD_CAPS;
use domain::members::Member;
use domain::problems::CapReached;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::upload_log::CountedUploads;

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
    let caps = IMAGE_UPLOAD_CAPS.in_force(member.consented_at(), now);
    let mut connection = pool.acquire().await?;
    let counted = CountedUploads::read(&mut connection, member.id(), caps.counted_after()).await?;
    Ok(caps.judge(counted.of_images()).err())
}
