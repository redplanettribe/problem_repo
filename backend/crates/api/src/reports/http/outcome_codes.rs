//! The outcome codes the feature's pages of the site can receive, one enum per page and kind
//! (ADR 0028). When a code is sent is said on its variant.

use domain::reports::ReportError;
use serde::Serialize;
use utoipa::ToSchema;

use crate::http::redirect::{OutcomeCode, OutcomeKind};

/// Why a **Report** sent from its form was refused. The forms about a **Problem**, about a
/// **Solution** and about a **Comment** are one page over what is reported, so they have one set.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ReportPageError {
    /// None of the four reasons was picked.
    #[serde(rename = "motivo")]
    NoReason,
    /// The text has over 1,000 characters.
    #[serde(rename = "largo")]
    TextTooLong,
    /// What was typed as the reply address is not an email address.
    #[serde(rename = "correo")]
    InvalidReplyAddress,
    /// The client already sent 3 **Reports** in the last hour or 10 in the last day, about
    /// **Problems**, **Solutions** and **Comments** together.
    #[serde(rename = "limite")]
    TooMany,
}

impl OutcomeCode for ReportPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

impl From<ReportError> for ReportPageError {
    fn from(error: ReportError) -> Self {
        match error {
            ReportError::NoReason => Self::NoReason,
            ReportError::TextTooLong => Self::TextTooLong,
            ReportError::InvalidReplyAddress => Self::InvalidReplyAddress,
        }
    }
}
