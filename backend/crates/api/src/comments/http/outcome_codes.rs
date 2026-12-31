//! The outcome codes about **Comments** (ADR 0028): one group for each kind, both nested by the sets of
//! the pages of a **Problem** and of a **Solution**, where a thread is read, each in its own feature;
//! and the sets of the feature's own pages, where a **Comment** is edited and where a **Member** finds
//! all of theirs.
//! When a code is sent is said on its variant.

use domain::comments::CommentTextError;
use domain::problems::CapReached;
use serde::Serialize;
use utoipa::ToSchema;

use crate::http::redirect::{OutcomeCode, OutcomeKind};

/// Why something sent from a thread was refused: a **Comment** or a **Reply** not written, in the
/// order of the checks, then a **Vote** on one. The form that writes comes back with its text. For
/// a **Reply**, `responder` travels with the code: the number of the **Comment** whose form that
/// is.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum CommentCode {
    /// The **Member** is **Blocked**. Judged before the text.
    #[serde(rename = "comentario-bloqueado")]
    Blocked,
    /// The text is blank.
    #[serde(rename = "comentario-vacio")]
    Blank,
    /// The text has over 2,000 characters, once cleaned.
    #[serde(rename = "comentario-largo")]
    TooLong,
    /// The **Post** is **Hidden**. Sent only to the **Member** who posted it: anyone else is led to
    /// the `404` page.
    #[serde(rename = "comentario-publicacion-oculta")]
    HiddenPost,
    /// The **Comment** answered was removed, or it or the one above it is **Hidden**. The **Reply**
    /// comes back in the form at the end of the thread, with no `responder`.
    #[serde(rename = "comentario-no-disponible")]
    AnsweredUnavailable,
    /// The **Member** wrote the same text in the same place more than 10 minutes ago, and it is still
    /// there, a **Hidden** one included. The number of that one travels with the code, as
    /// `comentario`. One of the last 10 minutes is answered as a success instead.
    #[serde(rename = "comentario-repetido")]
    AlreadyWritten,
    /// The **Comment** already has the 100 **Replies** it takes.
    #[serde(rename = "respuestas-completas")]
    Full,
    /// The whole site took 200 **Comments** in the last hour or 600 in the last day, which closes
    /// commenting for everyone. The wait until one more fits travels with it, as with each cap.
    #[serde(rename = "limite-comentarios-sitio")]
    SiteWide,
    /// The **Member** wrote 2 in the last minute.
    #[serde(rename = "limite-comentarios-minuto")]
    PerMinute,
    /// The **Member** consented within the last 24 hours, and wrote 10 in the last day.
    #[serde(rename = "limite-comentarios-primer-dia")]
    FirstDay,
    /// The **Member** wrote 50 in the last day.
    #[serde(rename = "limite-comentarios-diario")]
    PerDay,
    /// The pill of a **Comment** or of a **Reply** was pressed by a **Blocked** **Member**, who neither
    /// casts a **Vote** nor withdraws one. Told at the head of the thread, with no form and no text.
    /// Apart from the code of a **Post's** pill, which the page tells above the thread.
    #[serde(rename = "voto-comentario-bloqueado")]
    VoteBlocked,
}

impl From<CommentTextError> for CommentCode {
    fn from(error: CommentTextError) -> Self {
        match error {
            CommentTextError::Blank => Self::Blank,
            CommentTextError::TooLong => Self::TooLong,
        }
    }
}

impl From<CapReached> for CommentCode {
    fn from(reached: CapReached) -> Self {
        match reached {
            CapReached::SiteWide(_) => Self::SiteWide,
            CapReached::PerMinute(_) => Self::PerMinute,
            CapReached::FirstDay(_) => Self::FirstDay,
            CapReached::PerDay(_) => Self::PerDay,
        }
    }
}

/// Why an edit sent from the edit page of a **Comment**, a **Reply** or not, was refused, in the order
/// of the checks. The page comes back with the text typed.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum CommentEditPageError {
    /// The **Member** is **Blocked**. Judged before the **Comment** is looked for.
    #[serde(rename = "comentario-bloqueado")]
    Blocked,
    /// The **Post** it is under is **Hidden**. Sent only when the **Member** posted that too: anyone
    /// else sees no **Comment** there, and is led to the `404` page.
    #[serde(rename = "comentario-publicacion-oculta")]
    HiddenPost,
    /// The **Comment** is **Hidden**: a maintainer is reviewing it.
    #[serde(rename = "comentario-oculto")]
    Hidden,
    /// The text is blank.
    #[serde(rename = "comentario-vacio")]
    Blank,
    /// The text has over 2,000 characters, once cleaned.
    #[serde(rename = "comentario-largo")]
    TooLong,
}

impl OutcomeCode for CommentEditPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

impl From<CommentTextError> for CommentEditPageError {
    fn from(error: CommentTextError) -> Self {
        match error {
            CommentTextError::Blank => Self::Blank,
            CommentTextError::TooLong => Self::TooLong,
        }
    }
}

/// What was done to a **Comment** just before the browser was sent to it, or to the thread it was in.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum CommentNoticeCode {
    /// The **Member** wrote it directly under the **Post**, or the same one within the last 10
    /// minutes.
    #[serde(rename = "comentario-publicado")]
    Written,
    /// The same, of a **Reply**.
    #[serde(rename = "respuesta-publicada")]
    ReplyWritten,
    /// The **Member** saved its edit form, whether or not it changed anything; a **Reply** too.
    #[serde(rename = "comentario-editado")]
    Edited,
    /// The **Member** removed it, now or by an earlier press; a **Reply** too. The thread it stood in
    /// says so.
    #[serde(rename = "comentario-eliminado")]
    Removed,
}

/// What was done to a **Comment** just before the browser was sent to its **Member's** own list of the
/// **Comments** they wrote.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum OwnCommentsPageNotice {
    /// The **Member** removed it, now or by an earlier press; a **Reply** too. "Eliminar" was pressed on
    /// the list, or there is no thread they may go back to.
    #[serde(rename = "comentario-eliminado")]
    Removed,
}

impl OutcomeCode for OwnCommentsPageNotice {
    const KIND: OutcomeKind = OutcomeKind::Notice;
}
