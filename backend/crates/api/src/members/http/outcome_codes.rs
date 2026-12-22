//! The outcome codes the feature's pages of the site can receive, one enum per page and kind
//! (ADR 0028). When a code is sent is said on its variant.

use serde::Serialize;
use utoipa::ToSchema;

use crate::http::redirect::{OutcomeCode, OutcomeKind};
use crate::http::upload_form::PictureCode;

/// Why a form sent from `/perfil` was refused.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum ProfilePageError {
    /// The file was not kept.
    Picture(PictureCode),
    /// No file would be: the **Member** is **Blocked**, or a cap is reached.
    AvatarSetting(AvatarSettingCode),
}

impl OutcomeCode for ProfilePageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// Why the **Member** may not set an **Avatar** now, whatever the file.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum AvatarSettingCode {
    /// The **Member** is **Blocked**: they may remove their **Avatar**, not set one.
    #[serde(rename = "bloqueado")]
    Blocked,
    /// The whole site took 100 uploads in the last hour or 300 in the last day, which closes
    /// uploading for everyone.
    #[serde(rename = "limite-sitio")]
    SiteCap,
    /// The **Member** changed their **Avatar** 3 times in the last day. The wait until one more
    /// change fits travels with it.
    #[serde(rename = "limite-diario")]
    DailyCap,
}

/// What a form sent from `/perfil` did.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ProfilePageNotice {
    /// The **Avatar** was set.
    #[serde(rename = "foto-guardada")]
    AvatarSaved,
}

impl OutcomeCode for ProfilePageNotice {
    const KIND: OutcomeKind = OutcomeKind::Notice;
}
