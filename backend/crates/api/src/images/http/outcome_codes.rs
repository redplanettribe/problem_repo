//! The outcome codes the feature's pages of the site can receive, one enum per page and kind
//! (ADR 0028), and the enums nested in them. When a code is sent is said on its variant.

use domain::images::ImageError;
use domain::problems::CapReached;
use serde::Serialize;
use utoipa::ToSchema;

use crate::http::redirect::{OutcomeCode, OutcomeKind};
use crate::http::upload_form::PictureCode;

/// Why an **Image** sent from the form that adds one was refused. A **Problem's** form and a
/// **Solution's** are one page over two kinds of post, so they have one set.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum ImagePageError {
    /// The description breaks a rule.
    Description(ImageDescriptionCode),
    /// The file was not kept.
    Picture(PictureCode),
    /// A cap on uploads is reached.
    Cap(ImageCapCode),
}

impl OutcomeCode for ImagePageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// The rule the description of an **Image** breaks, read as one line.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ImageDescriptionCode {
    /// It has over 200 characters.
    #[serde(rename = "descripcion-larga")]
    TooLong,
}

impl From<ImageError> for ImageDescriptionCode {
    fn from(error: ImageError) -> Self {
        match error {
            ImageError::DescriptionTooLong => Self::TooLong,
        }
    }
}

/// The cap on uploads that refused an **Image**, counted from every upload in a rolling window, one
/// since deleted included (ADR 0019).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ImageCapCode {
    /// The whole site took 100 uploads in the last hour or 300 in the last day, **Avatars**
    /// included, which closes uploading for everyone.
    #[serde(rename = "limite-sitio")]
    SiteWide,
    /// The **Member** consented within the last 24 hours, and added 3 **Images** in the last day,
    /// to **Problems** and **Solutions** together. The wait until one more fits travels with it.
    #[serde(rename = "limite-primer-dia")]
    FirstDay,
    /// The **Member** added 10 **Images** in the last day, counted in the same way. The wait
    /// until one more fits travels with it.
    #[serde(rename = "limite-diario")]
    PerDay,
}

impl From<CapReached> for ImageCapCode {
    fn from(reached: CapReached) -> Self {
        match reached {
            CapReached::SiteWide(_) => Self::SiteWide,
            CapReached::FirstDay(_) => Self::FirstDay,
            // IMAGE_UPLOAD_CAPS has no cap by the minute, so this answers only the daily one.
            CapReached::PerDay(_) | CapReached::PerMinute(_) => Self::PerDay,
        }
    }
}
