//! The response DTOs of an **Image**, which the read of a **Problem** and the read of a
//! **Solution** both carry: the posts' features take them from the feature's surface, so the
//! contract holds one `Image` whichever kind of post it hangs from.

use domain::images::{NotAdded, judge_adding};
use domain::problems::CapReached;
use serde::Serialize;
use utoipa::ToSchema;

use crate::http::wait::WaitResponse;
use crate::images::infrastructure::ImageReadModel;

/// An **Image** of a Problem or of a Solution: a picture its poster added, kept as a JPEG at most
/// 1600 pixels on its longest side, and at most 400 for lists.
// Named `Image` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Image)]
pub struct ImageResponse {
    /// 32 lowercase hexadecimal digits, which its address carries; never changed.
    pub key: String,
    /// What its poster said it shows, for whoever cannot see it: one line of at most 200
    /// characters; null when they said nothing, and the page gives its own alt text.
    #[schema(required = true)]
    pub description: Option<String>,
    /// The width of the 1600 px version, in pixels, so the page keeps its place as it loads.
    #[schema(minimum = 1, maximum = 1600)]
    pub width: i64,
    /// Its height, in pixels.
    #[schema(minimum = 1, maximum = 1600)]
    pub height: i64,
}

impl From<ImageReadModel> for ImageResponse {
    fn from(image: ImageReadModel) -> Self {
        Self {
            key: image.key,
            description: image.description,
            width: image.width,
            height: image.height,
        }
    }
}

/// Whether the **Member** a Problem or a Solution was posted by may add one more **Image** to it
/// now. The refusal is null when they may.
// Named `ImageAdding` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ImageAdding)]
pub struct ImageAddingResponse {
    /// Why one more would be refused now, or null when it would not.
    #[schema(required = true)]
    pub refusal: Option<ImageAddingRefusalResponse>,
    /// How long until one more fits, for the Member's own cap; null otherwise, the site's cap
    /// included, which closes uploading for an unknown while.
    #[schema(required = true)]
    pub wait: Option<WaitResponse>,
}

impl ImageAddingResponse {
    /// For a post of either kind that is `hidden` or not and holds `held` **Images**, posted by a
    /// Member the upload `cap` refuses one more from, if one does. The post's own reasons come
    /// first, as the upload checks them before it reads the file and the caps after.
    #[must_use]
    pub fn new(hidden: bool, held: usize, cap: Option<CapReached>) -> Self {
        let judged = judge_adding(hidden, held)
            .and_then(|()| cap.map_or(Ok(()), |reached| Err(NotAdded::CapReached(reached))));
        let (refusal, wait) = match judged {
            Ok(()) => (None, None),
            Err(NotAdded::Hidden) => (Some(ImageAddingRefusalResponse::Hidden), None),
            // The poster asks about their own post, so it is never someone else's.
            Err(NotAdded::Full | NotAdded::NoPost) => {
                (Some(ImageAddingRefusalResponse::Three), None)
            }
            // The form says to try later, as the route's answer carries no wait either.
            Err(NotAdded::CapReached(reached @ CapReached::SiteWide(_))) => {
                (Some(ImageAddingRefusalResponse::from(reached)), None)
            }
            Err(NotAdded::CapReached(reached)) => (
                Some(ImageAddingRefusalResponse::from(reached)),
                Some(WaitResponse::from(reached.wait())),
            ),
        };
        Self { refusal, wait }
    }
}

/// Why one more **Image** would be refused now. The post's own reasons come before the caps,
/// and the whole site's cap before the Member's.
// Named `ImageAddingRefusal` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = ImageAddingRefusal)]
pub enum ImageAddingRefusalResponse {
    /// A maintainer hid the post, which takes no new Images.
    Hidden,
    /// The post already holds 3 Images; one must be deleted first.
    Three,
    /// The whole site took 100 uploads in the last hour or 300 in the last day, Images and
    /// Avatars together: uploading is closed for everyone, while posting stays open.
    SiteWide,
    /// The Member, within 24 hours of consenting, added 3 Images in the last day, to Problems
    /// and Solutions together.
    FirstDay,
    /// The Member added 10 Images in the last day, to Problems and Solutions together.
    PerDay,
}

impl From<CapReached> for ImageAddingRefusalResponse {
    fn from(reached: CapReached) -> Self {
        match reached {
            CapReached::SiteWide(_) => Self::SiteWide,
            CapReached::FirstDay(_) => Self::FirstDay,
            // Images have no cap by the minute, so this is only ever the daily one.
            CapReached::PerDay(_) | CapReached::PerMinute(_) => Self::PerDay,
        }
    }
}
