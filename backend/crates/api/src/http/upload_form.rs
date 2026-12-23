//! The multipart body of a form that uploads a picture: the one that adds an **Image**, its
//! `description` then its `file`, and the one that sets an **Avatar**, its `file` alone.

use axum::extract::Multipart;
use axum::extract::multipart::{Field, MultipartError};
use domain::images::application::CleaningRefusal;
use serde::Serialize;
use utoipa::ToSchema;

use crate::http::error::AppError;

/// The most a body sent to the route may weigh before axum stops reading it: above the 10 MiB
/// Next.js forwards at most, so that a file too heavy is refused by the cleaner, with its own
/// sentence, rather than by axum's 2 MB default (spec #281, "What is accepted").
pub const UPLOAD_BODY_MAX: usize = 12 * 1024 * 1024;

/// Why the file of a form that uploads a picture was not kept.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum PictureCode {
    /// It weighs over 8 MB, claims over 50 megapixels, or its part never ended: a body cut short.
    #[serde(rename = "pesada")]
    TooHeavy,
    /// It is no picture the site reads.
    #[serde(rename = "ilegible")]
    Unreadable,
    /// Too many files are being cleaned at once.
    #[serde(rename = "ocupado")]
    Busy,
}

impl From<CleaningRefusal> for PictureCode {
    fn from(refusal: CleaningRefusal) -> Self {
        match refusal {
            CleaningRefusal::TooHeavy => Self::TooHeavy,
            CleaningRefusal::Unreadable => Self::Unreadable,
            CleaningRefusal::Busy => Self::Busy,
        }
    }
}

/// What the form sent, read to the end of the body.
pub struct UploadForm {
    /// The description as typed; empty when the field was empty or absent, as an **Avatar's**
    /// form always has it.
    pub description: String,
    /// The file, or [`CleaningRefusal::TooHeavy`] when its part never ended: Next.js cuts a
    /// body above 10 MiB short and forwards what it has with no error.
    pub file: Result<Vec<u8>, CleaningRefusal>,
    /// How many bytes of the file arrived, for the log.
    pub file_bytes: usize,
}

/// Reads every part of `multipart` to the end of the body, so that whatever the route answers,
/// Node has sent all it had: a route that answered before would leave Node to answer its bare
/// `500` in place of the `303` (#167).
///
/// Parts other than `description` and `file` are read and ignored.
///
/// # Errors
///
/// [`AppError::BadRequest`] when the body is not a multipart form, breaks before the file
/// began, or has no file part at all.
pub async fn read_upload(mut multipart: Multipart) -> Result<UploadForm, AppError> {
    let mut description = String::new();
    let mut file: Option<Vec<u8>> = None;
    let mut cut_short = false;
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(field)) => field,
            Ok(None) => break,
            Err(error) => {
                if file.is_none() {
                    return Err(malformed(&error));
                }
                // A body that breaks once the file began is a file part that never ended.
                cut_short = true;
                break;
            }
        };
        let read = match field.name() {
            Some("description") => field.text().await.map(|text| description = text),
            Some("file") => read_to_end(field, Some(file.insert(Vec::new()))).await,
            _ => read_to_end(field, None).await,
        };
        if let Err(error) = read {
            if file.is_none() {
                return Err(malformed(&error));
            }
            cut_short = true;
            break;
        }
    }
    let Some(file) = file else {
        return Err(AppError::BadRequest("the form has no file".to_owned()));
    };
    Ok(UploadForm {
        description,
        file_bytes: file.len(),
        file: if cut_short {
            Err(CleaningRefusal::TooHeavy)
        } else {
            Ok(file)
        },
    })
}

/// Reads `field` to its end, into `bytes` when they are wanted.
async fn read_to_end(
    mut field: Field<'_>,
    mut bytes: Option<&mut Vec<u8>>,
) -> Result<(), MultipartError> {
    while let Some(chunk) = field.chunk().await? {
        if let Some(bytes) = bytes.as_deref_mut() {
            bytes.extend_from_slice(&chunk);
        }
    }
    Ok(())
}

fn malformed(error: &MultipartError) -> AppError {
    AppError::BadRequest(error.body_text())
}
