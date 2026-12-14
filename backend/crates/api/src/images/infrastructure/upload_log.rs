//! The log of uploads the caps count (spec #281, "The tables"): read and written in the
//! transaction that adds an **Image** or sets an **Avatar**, and read by the reads that say
//! whether one more fits (queries.rs).

use domain::members::MemberId;
use domain::problems::{CapReached, CapsInForce, PostingCap, StoredPosts};
use sqlx::PgConnection;
use time::OffsetDateTime;

/// What a picture was uploaded as, as the log's `kind` names it. A **Member's** caps count
/// each kind apart; the whole site's count both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadKind {
    /// An **Image** added to a post.
    Image,
    /// An **Avatar** set on a **Member**.
    Avatar,
}

impl UploadKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Avatar => "avatar",
        }
    }
}

/// Whether `caps` let the **Member** `member_id` upload one more picture of `kind`, against the
/// uploads logged after `caps.counted_after()`, and if so the site-wide cap it fills, as
/// [`CapsInForce::judge`] answers. Inside a transaction that locks the Member, two uploads of
/// theirs cannot both be let in by the same count.
///
/// # Errors
///
/// The database's, when the log cannot be read.
pub async fn judge_upload(
    connection: &mut PgConnection,
    kind: UploadKind,
    member_id: MemberId,
    caps: &CapsInForce,
) -> Result<Result<Option<PostingCap>, CapReached>, sqlx::Error> {
    let counted = CountedUploads::read(connection, kind, member_id, caps.counted_after()).await?;
    Ok(caps.judge(counted.as_stored_posts()))
}

/// Logs an upload of a picture of `kind` by the **Member** `member_id` at `uploaded_at`.
///
/// # Errors
///
/// The database's refusal; the caller's transaction must then be rolled back.
pub async fn log_upload(
    connection: &mut PgConnection,
    kind: UploadKind,
    member_id: MemberId,
    uploaded_at: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO picture_uploads (kind, member_id, uploaded_at) VALUES ($1, $2, $3)",
        kind.as_str(),
        member_id.as_uuid(),
        uploaded_at,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// The uploads logged after a moment, as the caps count them.
struct CountedUploads {
    /// When each picture across the site was uploaded, **Images** and **Avatars** together,
    /// those of **Members** who left included.
    across_the_site: Vec<OffsetDateTime>,
    /// When each picture of one kind by one **Member** was uploaded.
    by_the_member: Vec<OffsetDateTime>,
}

impl CountedUploads {
    /// The uploads logged after `after`, for the **Member** `member_id`'s pictures of `kind`.
    async fn read(
        connection: &mut PgConnection,
        kind: UploadKind,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<Self, sqlx::Error> {
        let across_the_site = sqlx::query_scalar!(
            "SELECT uploaded_at FROM picture_uploads WHERE uploaded_at > $1",
            after,
        )
        .fetch_all(&mut *connection)
        .await?;
        let by_the_member = sqlx::query_scalar!(
            "SELECT uploaded_at FROM picture_uploads
             WHERE member_id = $1 AND uploaded_at > $2 AND kind = $3",
            member_id.as_uuid(),
            after,
            kind.as_str(),
        )
        .fetch_all(&mut *connection)
        .await?;
        Ok(Self {
            across_the_site,
            by_the_member,
        })
    }

    fn as_stored_posts(&self) -> StoredPosts<'_> {
        StoredPosts {
            across_the_site: &self.across_the_site,
            by_the_member: &self.by_the_member,
        }
    }
}
