//! The outcome codes a **Solution's** page can receive, one enum per kind (ADR 0028), and the
//! groups of codes that forms about a **Solution** are refused with, which the sets of the pages
//! that receive them nest: this one's, and that of a **Problem's** page, which is in the Problems
//! feature. When a code is sent is said on its variant.

use domain::problems::CapReached;
use domain::solutions::WithdrawalRefusal;
use serde::Serialize;
use utoipa::ToSchema;

use crate::http::redirect::{OutcomeCode, OutcomeKind};
use crate::problems::{HiddenPostCode, PostingCapCode, VoteCode};

/// Why a form that leads to the page of a **Solution** was refused. The browser does not send the
/// fragment, so every block of the page reads the same `error`: each has an enum of its own here.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum SolutionPageError {
    /// The **Solution** was not said to address another **Problem**, which the block "¿Atiende otro
    /// Problema?" says.
    Addressing(AddressingCode),
    /// The pill of the page was pressed, and its **Vote** neither cast nor withdrawn.
    Vote(VoteCode),
    /// What its poster sent would change a **Hidden** **Solution**.
    Edit(HiddenPostCode),
}

impl OutcomeCode for SolutionPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// What was done just before the browser was sent to the page of a **Solution**. The Images and the
/// Reports features send theirs too.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum SolutionPageNotice {
    /// The site received a **Report** about it, stored or not, so that a script cannot tell which.
    #[serde(rename = "reporte")]
    Reported,
    /// Its poster saved the edit form, whether or not it changed anything.
    #[serde(rename = "editado")]
    Edited,
    /// The **Member** posted it from its **Repository**, for a **Problem** on the site, or the same
    /// one within the last 10 minutes. One posted from a **Problem's** page leads to that page.
    #[serde(rename = "solucion-publicada")]
    Posted,
    /// The same, with a new **Problem** posted with it.
    #[serde(rename = "solucion-y-problema-publicados")]
    PostedWithProblem,
    /// Its poster added an **Image**.
    #[serde(rename = "imagen-agregada")]
    ImageAdded,
    /// Its poster deleted an **Image**.
    #[serde(rename = "imagen-eliminada")]
    ImageDeleted,
    /// A **Member** said on the page that it addresses another **Problem**, or said the same within
    /// the last 10 minutes.
    #[serde(rename = "solucion-enlazada")]
    AddressesAnother,
}

impl OutcomeCode for SolutionPageNotice {
    const KIND: OutcomeKind = OutcomeKind::Notice;
}

/// Why the block "¿Atiende otro Problema?" of a **Solution's** page sent back the **Problem** picked.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum AddressingCode {
    /// There is no **Problem** to say it of.
    Problem(ProblemChoiceCode),
    /// The **Member** may not say it at all.
    Form(SolutionFormCode),
    /// It was said of the **Problem** before.
    Addressed(AddressedProblemCode),
    /// A cap on saying that a **Solution** addresses a **Problem** is reached.
    StatementCap(StatementCapCode),
}

/// Why the **Problem** chosen on the site for a **Solution** was refused, at the block of a
/// **Solution's** page and in the form that posts one from its **Repository**.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ProblemChoiceCode {
    /// The form names none, or no number one could have.
    #[serde(rename = "problema")]
    NoneChosen,
    /// Nobody can see it: it is **Hidden**, **Removed** or never was, which the person is not told
    /// apart.
    #[serde(rename = "problema-no-disponible")]
    Unavailable,
}

/// Why the **Problem** picked at the block of a **Solution's** page needs no statement. Not
/// [`ProposalRefusal::AlreadyAddresses`], though spelled the same: there the **Problem** is the
/// page's, and what travels with the code is the **Solution's** number.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum AddressedProblemCode {
    /// The **Solution** already addresses it, whoever said so, unless the same **Member** did within
    /// the last 10 minutes, which is answered as a success. The **Problem's** number travels
    /// with the code.
    #[serde(rename = "ya-atiende")]
    AlreadyAddresses,
}

/// Why the block "Proponer una Solución" of a **Problem's** page sent back what a step of proposing
/// one sent: the check of its **Repository**, the post or the statement that one addresses the
/// **Problem**.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum ProposingCode {
    /// The **Member** may not post at all.
    Form(SolutionFormCode),
    /// The check found no **Repository** to go on with.
    Check(RepositoryCheckCode),
    /// The second step has nothing to confirm or fill in, as its read says too.
    Proposal(ProposalRefusal),
    /// A cap on saying that a **Solution** addresses a **Problem** is reached.
    StatementCap(StatementCapCode),
    /// A cap on posting **Solutions**, counted apart from the **Problems**, is reached.
    PostingCap(PostingCapCode),
}

/// Why a form about a **Solution** was refused for who sent it, and not for what it holds.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum SolutionFormCode {
    /// The **Member** is **Blocked**, judged before what they sent, but for a form of a
    /// **Solution's** page that names no **Problem**, which is refused for that first.
    #[serde(rename = "bloqueado")]
    Blocked,
}

/// Why the check of a **Repository** was refused, or found none that can be posted.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum RepositoryCheckCode {
    /// What was typed is no address of a **Repository** on GitHub, GitLab.com or Codeberg, an SSH
    /// address included.
    #[serde(rename = "repositorio-otro-sitio")]
    OtherSite,
    /// The **Member** checked 20 **Repositories** in the last 24 hours. The wait until one more
    /// fits travels with it.
    #[serde(rename = "limite-comprobaciones")]
    ChecksUsedUp,
    /// The host has no public **Repository** there, a missing one and a private one alike.
    #[serde(rename = "repositorio-no-encontrado")]
    NoPublicRepository,
    /// The host could not answer, or was sent no request because its limit is spent.
    #[serde(rename = "repositorio-sin-respuesta")]
    HostCouldNotAnswer,
}

/// Why the second step of posting a **Solution** cannot go on: what its read answers, and the code
/// the page of the first step takes as its `error`.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum ProposalRefusal {
    /// No check this **Member** made of the **Repository** in the last hour found it public.
    #[serde(rename = "repositorio-vencido")]
    NoUsableCheck,
    /// The **Repository** is a **Solution** that already addresses this **Problem**, whose number
    /// travels with the code.
    #[serde(rename = "ya-atiende")]
    AlreadyAddresses,
    /// The **Repository** is a **Hidden** **Solution**, its poster told the same; or nobody can see
    /// the **Solution** that was to be said to address the **Problem**.
    #[serde(rename = "solucion-no-disponible")]
    Unavailable,
}

/// The cap that refused the statement that a **Solution** addresses a **Problem**, counted from
/// every one the **Member** made in a rolling window, one undone since included. Posting a
/// **Solution** never counts. The wait until one more fits travels with each.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum StatementCapCode {
    /// The **Member** made one in the last minute.
    #[serde(rename = "limite-enlazar-minuto")]
    PerMinute,
    /// The **Member** consented within the last 24 hours, and made 5 in the last day.
    #[serde(rename = "limite-enlazar-primer-dia")]
    FirstDay,
    /// The **Member** made 10 in the last day.
    #[serde(rename = "limite-enlazar-diario")]
    PerDay,
}

impl From<CapReached> for StatementCapCode {
    fn from(reached: CapReached) -> Self {
        match reached {
            CapReached::PerMinute(_) => Self::PerMinute,
            CapReached::FirstDay(_) => Self::FirstDay,
            // No cap on statements is the whole site's.
            CapReached::PerDay(_) | CapReached::SiteWide(_) => Self::PerDay,
        }
    }
}

/// Why "Quitar de este Problema" left the **Solution** on the **Problem's** page.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum WithdrawalCode {
    /// Nobody can see the **Solution** any more. Not [`ProposalRefusal::Unavailable`], which the
    /// page says at the block, of a **Solution** just proposed.
    #[serde(rename = "desenlazar-no-disponible")]
    Unavailable,
    /// Another **Member** said that it addresses the **Problem**, or one who left the site.
    #[serde(rename = "desenlazar-ajena")]
    NotTheirs,
    /// It is the last **Problem** the **Solution** is said to address, **Hidden** ones counted.
    #[serde(rename = "desenlazar-ultima")]
    Last,
}

impl From<WithdrawalRefusal> for WithdrawalCode {
    fn from(refusal: WithdrawalRefusal) -> Self {
        match refusal {
            WithdrawalRefusal::NotTheirs => Self::NotTheirs,
            WithdrawalRefusal::Last => Self::Last,
        }
    }
}
