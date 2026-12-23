//! The outcome codes the feature's pages of the site can receive, one enum per page and kind
//! (ADR 0028). When a code is sent is said on its variant.

use domain::members::UsernameError;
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

/// Why the browser is at `/entrar` with no **Login code** sent, or with none that still counts.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum LoginPageError {
    /// What was typed is not an email address.
    #[serde(rename = "correo")]
    InvalidAddress,
    /// The address or the client was sent as many codes as a login cap allows. The wait until
    /// another may be asked for travels with it, always in minutes.
    #[serde(rename = "limite")]
    TooMany,
    /// No code can be sent to anyone now: the site-wide cap is reached, or the email could not be
    /// sent.
    #[serde(rename = "cerrado")]
    SendingClosed,
    /// The form of the **Username** page was sent with no live **Pending login**, most likely
    /// because its hour passed. The site sends it too, when the code page or the **Username** page is
    /// opened after that hour.
    #[serde(rename = "caducado")]
    NoPendingLogin,
}

impl OutcomeCode for LoginPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// Why the **Login code** typed at `/entrar/codigo` logged nobody in.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum LoginCodePageError {
    /// The browser carries no login cookie: the code was asked for from another one.
    #[serde(rename = "navegador")]
    OtherBrowser,
    /// What was typed is not 6 digits. It takes no try.
    #[serde(rename = "formato")]
    NotSixDigits,
    /// It is not the code that was sent. The login attempt says how many tries are left.
    #[serde(rename = "incorrecto")]
    Wrong,
    /// The code no longer works: its 10 minutes passed, its tries ran out, or the login attempt the
    /// browser's cookie names is gone, because it was used or cleaned up.
    #[serde(rename = "caducado")]
    Void,
}

impl OutcomeCode for LoginCodePageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// What asking for a **Login code** did, beyond sending it.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum LoginCodePageNotice {
    /// The code sent replaces the one this browser already had for the address.
    #[serde(rename = "reenviado")]
    SentAgain,
}

impl OutcomeCode for LoginCodePageNotice {
    const KIND: OutcomeKind = OutcomeKind::Notice;
}

/// Why the form at `/entrar/nombre` made nobody a **Member**. What was typed as the **Username**
/// travels with every one.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum UsernamePageError {
    /// The **Username** has fewer than 3 characters.
    #[serde(rename = "corto")]
    TooShort,
    /// It has more than 20 characters.
    #[serde(rename = "largo")]
    TooLong,
    /// It holds a space or other whitespace.
    #[serde(rename = "espacios")]
    ContainsSpace,
    /// It holds a character that is not a letter of the Spanish alphabet, a digit or `_`.
    #[serde(rename = "caracteres")]
    InvalidCharacter,
    /// It starts with a digit or `_`.
    #[serde(rename = "inicio")]
    DoesNotStartWithLetter,
    /// It ends with `_`.
    #[serde(rename = "final")]
    EndsWithUnderscore,
    /// It is not available: taken, retired, reserved or offensive, and the person is not told
    /// which.
    #[serde(rename = "ocupado")]
    NotAvailable,
    /// One of the two boxes is not ticked.
    #[serde(rename = "casillas")]
    BoxesNotTicked,
}

impl OutcomeCode for UsernamePageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

impl From<UsernameError> for UsernamePageError {
    fn from(error: UsernameError) -> Self {
        match error {
            UsernameError::TooShort => Self::TooShort,
            UsernameError::TooLong => Self::TooLong,
            UsernameError::ContainsSpace => Self::ContainsSpace,
            UsernameError::InvalidCharacter => Self::InvalidCharacter,
            UsernameError::DoesNotStartWithLetter => Self::DoesNotStartWithLetter,
            UsernameError::EndsWithUnderscore => Self::EndsWithUnderscore,
            UsernameError::NotAvailable => Self::NotAvailable,
        }
    }
}

/// Why the form at `/privacidad/aceptar` recorded no consent.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ConsentPageError {
    /// The box is not ticked.
    #[serde(rename = "casilla")]
    BoxNotTicked,
}

impl OutcomeCode for ConsentPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}
