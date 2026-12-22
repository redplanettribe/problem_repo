//! The groups of outcome codes that forms about a **Solution** are refused with, which the sets of
//! the pages that receive them nest (ADR 0028): so far a **Problem's** page, whose set is in the
//! Problems feature. When a code is sent is said on its variant.

use domain::problems::CapReached;
use domain::solutions::WithdrawalRefusal;
use serde::Serialize;
use utoipa::ToSchema;

use crate::problems::PostingCapCode;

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
    /// The **Member** is **Blocked**, judged before what they sent.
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
