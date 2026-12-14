//! The log of uploads the caps count (spec #281, "The tables"), read in the transaction that
//! adds an **Image** and by the poster's read of their **Problem**.

use domain::images::IMAGE_UPLOAD_CAPS;
use domain::members::{Member, MemberId};
use domain::problems::{CapReached, StoredPosts};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

/// The uploads logged after a moment, as the caps count them.
pub(super) struct CountedUploads {
    /// When each picture across the site was uploaded, **Images** and **Avatars** together,
    /// those of **Members** who left included.
    across_the_site: Vec<OffsetDateTime>,
    /// When each **Image** of one **Member** was uploaded.
    images_by_the_member: Vec<OffsetDateTime>,
}

impl CountedUploads {
    /// The uploads logged after `after`, for the **Member** `member_id`.
    pub(super) async fn read(
        connection: &mut PgConnection,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<Self, sqlx::Error> {
        let across_the_site = sqlx::query_scalar!(
            "SELECT uploaded_at FROM picture_uploads WHERE uploaded_at > $1",
            after,
        )
        .fetch_all(&mut *connection)
        .await?;
        let images_by_the_member = sqlx::query_scalar!(
            "SELECT uploaded_at FROM picture_uploads
             WHERE member_id = $1 AND uploaded_at > $2 AND kind = 'image'",
            member_id.as_uuid(),
            after,
        )
        .fetch_all(&mut *connection)
        .await?;
        Ok(Self {
            across_the_site,
            images_by_the_member,
        })
    }

    /// The uploads as the caps on **Images** judge them.
    pub(super) fn of_images(&self) -> StoredPosts<'_> {
        StoredPosts {
            across_the_site: &self.across_the_site,
            by_the_member: &self.images_by_the_member,
        }
    }
}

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
