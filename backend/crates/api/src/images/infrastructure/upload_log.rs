//! The log of uploads the caps count (spec #281, "The tables"), read in the transaction that
//! adds an **Image** and by the poster's read of their **Problem** (queries.rs).

use domain::members::MemberId;
use domain::problems::StoredPosts;
use sqlx::PgConnection;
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
