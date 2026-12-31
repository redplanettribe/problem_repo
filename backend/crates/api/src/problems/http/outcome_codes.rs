//! The outcome codes the feature's pages of the site can receive, one enum per page and kind
//! (ADR 0028), and the enums nested in them, which every page that can receive a group of codes
//! shares. When a code is sent is said on its variant.

use domain::problems::{CapReached, CategoryError, ProblemError, TagError};
use serde::Serialize;
use utoipa::ToSchema;

use crate::comments::{CommentCode, CommentNoticeCode};
use crate::http::redirect::{OutcomeCode, OutcomeKind};
use crate::solutions::{ProposingCode, WithdrawalCode};

/// Why a post sent from `/publicar` was refused.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum PostingPageError {
    /// The title, the description or the **Place** breaks a rule.
    Text(ProblemTextCode),
    /// The choice of **Categories** breaks a rule.
    Categories(CategoriesCode),
    /// The **Tags** break a rule, or too many are new.
    Tags(TagsCode),
    /// The **Member** is **Blocked**, or posted the same **Problem** before.
    Form(ProblemFormCode),
    /// A posting cap is reached.
    Cap(PostingCapCode),
}

impl OutcomeCode for PostingPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// Why an edit sent from the edit page of a **Problem** was refused. It nests what posting does
/// but the posting caps, since an edit counts toward none.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum ProblemEditPageError {
    /// The title, the description or the **Place** breaks a rule.
    Text(ProblemTextCode),
    /// The choice of **Categories** breaks a rule.
    Categories(CategoriesCode),
    /// The **Tags** break a rule, or too many are new.
    Tags(TagsCode),
    /// The **Member** is **Blocked**, or posted the same **Problem** before.
    Form(ProblemFormCode),
}

impl OutcomeCode for ProblemEditPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// Why a form that leads to the page of a **Problem** was refused. The browser does not send the
/// fragment, so every block of the page reads the same `error`: each has an enum of its own here.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum ProblemPageError {
    /// A step of proposing a **Solution** was refused, which the block "Proponer una Solución"
    /// says.
    Proposing(ProposingCode),
    /// The pill of the page was pressed, and its **Vote** neither cast nor withdrawn.
    Vote(VoteCode),
    /// "Quitar de este Problema" was pressed, and the **Solution** still addresses the **Problem**.
    Withdrawal(WithdrawalCode),
    /// What its poster sent would change a **Hidden** **Problem**.
    Edit(HiddenPostCode),
    /// A **Comment** was not written, which the form it was sent from says, or a **Vote** on one was
    /// neither cast nor withdrawn, which the head of the thread says.
    Comment(CommentCode),
}

impl OutcomeCode for ProblemPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// What was done just before the browser was sent to the page of a **Problem**.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum ProblemPageNotice {
    /// Something about the **Problem** itself.
    Post(ProblemNoticeCode),
    /// A **Comment** was written, edited or removed in its thread.
    Comment(CommentNoticeCode),
}

impl OutcomeCode for ProblemPageNotice {
    const KIND: OutcomeKind = OutcomeKind::Notice;
}

/// What was done about a **Problem**, which its page says. The Images, the Reports and the Solutions
/// features send theirs too.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ProblemNoticeCode {
    /// The **Member** posted the **Problem**, or the same one within the last 10 minutes.
    #[serde(rename = "publicado")]
    Posted,
    /// Its poster saved the edit form, whether or not it changed anything.
    #[serde(rename = "editado")]
    Edited,
    /// The site received a **Report** about it or about a **Comment** under it, stored or not, so
    /// that a script cannot tell which.
    #[serde(rename = "reporte")]
    Reported,
    /// Its poster added an **Image**.
    #[serde(rename = "foto-agregada")]
    ImageAdded,
    /// Its poster deleted an **Image**.
    #[serde(rename = "foto-eliminada")]
    ImageDeleted,
    /// A **Member** posted a **Solution** for it, or the same one within the last 10 minutes.
    #[serde(rename = "solucion-publicada")]
    SolutionPosted,
    /// A **Member** said that a **Solution** already on the site addresses it, or said the same
    /// within the last 10 minutes.
    #[serde(rename = "solucion-enlazada")]
    SolutionAddresses,
    /// The **Member** who said that a **Solution** addresses it undid that, or nobody said it any
    /// more.
    #[serde(rename = "solucion-desenlazada")]
    SolutionWithdrawn,
}

/// Why a **Hidden** post was left as it was: a maintainer is reviewing it.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum HiddenPostCode {
    /// Its poster sent an edit or an **Image** for it. Judged after whether they are **Blocked**,
    /// and before what was sent.
    #[serde(rename = "edicion-oculto")]
    NotEditable,
}

/// Why a form sent from the home page was refused.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum HomePageError {
    /// The pill of a card was pressed, and its **Vote** neither cast nor withdrawn.
    Vote(VoteCode),
}

impl OutcomeCode for HomePageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// What was done just before the browser was sent to the home page. The page has no form of its
/// own that a notice answers: the Members, the Problems and the Solutions features each send theirs.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum HomePageNotice {
    /// The person became a **Member**, and their login was not on the way to another page.
    #[serde(rename = "bienvenida")]
    BecameMember,
    /// The person picked a **Username**, but another browser had made them a **Member** first: they
    /// are logged in with the one they had. Not sent either when the login was on the way to
    /// another page.
    #[serde(rename = "existente")]
    AlreadyMember,
    /// The **Member** left the site, so nobody is logged in.
    #[serde(rename = "despedida")]
    LeftTheSite,
    /// The **Member** removed a **Problem** they posted, now or by an earlier press, whatever
    /// **Privacy notice** they consented to.
    #[serde(rename = "problema-eliminado")]
    ProblemRemoved,
    /// The same, of a **Solution**.
    #[serde(rename = "solucion-eliminada")]
    SolutionRemoved,
}

impl OutcomeCode for HomePageNotice {
    const KIND: OutcomeKind = OutcomeKind::Notice;
}

/// Why a form sent from the list of **Problems** or from the list of **Solutions** was refused. The
/// two are one page over two kinds of post, so they have one set.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum PostListPageError {
    /// The pill of a card was pressed, and its **Vote** neither cast nor withdrawn.
    Vote(VoteCode),
}

impl OutcomeCode for PostListPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// Why a press of the pill of a post of either kind was refused, on any page that shows one.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum VoteCode {
    /// The **Member** is **Blocked**: they neither cast a **Vote** nor withdraw one. Judged before
    /// the post is looked for. Not sent when the pill was pressed on the page of a post nobody can
    /// see any more: that page is the `404` one, with no code.
    #[serde(rename = "voto-bloqueado")]
    Blocked,
}

/// The rule the text of a **Problem** breaks, once cleaned.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ProblemTextCode {
    /// The title is blank.
    #[serde(rename = "titulo")]
    BlankTitle,
    /// The title has over 120 characters.
    #[serde(rename = "titulo-largo")]
    TitleTooLong,
    /// The description is blank.
    #[serde(rename = "descripcion")]
    BlankDescription,
    /// The description has over 5,000 characters.
    #[serde(rename = "descripcion-larga")]
    DescriptionTooLong,
    /// The **Place** has over 80 characters. A blank one is no **Place**, and no refusal.
    #[serde(rename = "lugar-largo")]
    PlaceTooLong,
}

impl From<ProblemError> for ProblemTextCode {
    fn from(error: ProblemError) -> Self {
        match error {
            ProblemError::BlankTitle => Self::BlankTitle,
            ProblemError::TitleTooLong => Self::TitleTooLong,
            ProblemError::BlankDescription => Self::BlankDescription,
            ProblemError::DescriptionTooLong => Self::DescriptionTooLong,
            ProblemError::PlaceTooLong => Self::PlaceTooLong,
        }
    }
}

/// The rule the **Categories** ticked for a post of either kind break. A slug the list does not
/// hold counts as not ticked.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum CategoriesCode {
    /// None is ticked.
    #[serde(rename = "categoria")]
    NoneChosen,
    /// More than three are.
    #[serde(rename = "categorias-demasiadas")]
    TooMany,
    /// "Otro" is, with another.
    #[serde(rename = "categoria-otro")]
    OtherWithAnother,
}

impl From<CategoryError> for CategoriesCode {
    fn from(error: CategoryError) -> Self {
        match error {
            CategoryError::NoneChosen => Self::NoneChosen,
            CategoryError::TooMany => Self::TooMany,
            CategoryError::OtherWithAnother => Self::OtherWithAnother,
        }
    }
}

/// Why the **Tags** typed for a post of either kind were refused, its edit included.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum TagsCode {
    /// One is not 2 to 30 letters, digits, single spaces or hyphens, beginning and ending with a
    /// letter or a digit. The first such **Tag** travels with the code.
    #[serde(rename = "etiqueta-forma")]
    OutOfShape,
    /// A maintainer refused one, or merged it into one since refused. The first such **Tag**
    /// travels with the code, and the person is not told why.
    #[serde(rename = "etiqueta-no-disponible")]
    Unavailable,
    /// There are more than six, once each one a maintainer merged into another is read as that
    /// one.
    #[serde(rename = "etiquetas-demasiadas")]
    TooMany,
    /// Those nobody has used would take the **Member** past 20 new **Tags** in the last 24 hours,
    /// on **Problems** and **Solutions** together, counting those since taken off or whose post
    /// was **Removed**. The hours until they all fit travel with the code. Reusing a **Tag** is free. Here and not among the
    /// posting caps, since it refuses an edit too.
    #[serde(rename = "limite-etiquetas")]
    NewTagCap,
}

impl From<&TagError> for TagsCode {
    fn from(error: &TagError) -> Self {
        match error {
            TagError::OutOfShape { .. } => Self::OutOfShape,
            TagError::Unavailable { .. } => Self::Unavailable,
            TagError::TooMany => Self::TooMany,
        }
    }
}

/// Why the form of a **Problem**, posted or edited, was refused for who sent it or for what they
/// posted before, and not for a rule of its fields.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ProblemFormCode {
    /// The **Member** is **Blocked**, judged before any rule. An **Image** they send for a
    /// **Problem** of theirs is refused with it too, on the edit page.
    #[serde(rename = "bloqueado")]
    Blocked,
    /// The **Member** posted another **Problem** with the same title and description, as stored,
    /// that is still on the site, a **Hidden** one included, whatever its **Place**, its
    /// **Categories** and its **Tags**. Its number travels with the code. A post that repeats one
    /// of the last 10 minutes is answered as a success instead.
    #[serde(rename = "duplicado")]
    Duplicate,
}

/// The posting cap that refused a post of either kind, counted from every post of the kind stored
/// in a rolling window, a **Hidden** or a **Removed** one included (ADR 0019). The wait until one more fits
/// travels with each.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum PostingCapCode {
    /// The whole site took 60 in the last hour or 200 in the last day, which closes posting for
    /// everyone.
    #[serde(rename = "limite-sitio")]
    SiteWide,
    /// The **Member** posted one in the last minute.
    #[serde(rename = "limite-minuto")]
    PerMinute,
    /// The **Member** consented within the last 24 hours, and posted 2 in the last day.
    #[serde(rename = "limite-primer-dia")]
    FirstDay,
    /// The **Member** posted 5 in the last day.
    #[serde(rename = "limite-diario")]
    PerDay,
}

impl From<CapReached> for PostingCapCode {
    fn from(reached: CapReached) -> Self {
        match reached {
            CapReached::SiteWide(_) => Self::SiteWide,
            CapReached::PerMinute(_) => Self::PerMinute,
            CapReached::FirstDay(_) => Self::FirstDay,
            CapReached::PerDay(_) => Self::PerDay,
        }
    }
}
