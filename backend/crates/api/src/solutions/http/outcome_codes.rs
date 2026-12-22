//! The outcome codes the feature's pages of the site can receive, one enum per page and kind (ADR
//! 0028): a **Solution's** page, its edit page and the second step of proposing one. And the groups
//! of codes that forms about a **Solution** are refused with, which the sets of the pages that
//! receive them nest: these, and that of a **Problem's** page, which is in the Problems feature.
//! When a code is sent is said on its variant.

use domain::problems::CapReached;
use domain::solutions::{SolutionError, WhereToUseError, WithdrawalRefusal};
use serde::Serialize;
use utoipa::ToSchema;

use crate::http::redirect::{OutcomeCode, OutcomeKind};
use crate::problems::{CategoriesCode, HiddenPostCode, PostingCapCode, TagsCode, VoteCode};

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

/// Why the second step of proposing a **Solution** from a **Problem's** page sent the form back.
/// One that no change to the form answers, such as a posting cap, leads to the **Problem's** page
/// instead, with a [`ProposingCode`]. A **Repository** that became a **Solution** since has no code:
/// the step then asks to confirm that one.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum ProposalPageError {
    /// What was typed or ticked was refused.
    Fields(SolutionFieldsCode),
}

impl OutcomeCode for ProposalPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// Why an edit sent from the edit page of a **Solution** was refused. The Images feature sends one
/// too. No cap on posting is here, since an edit counts toward none.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum SolutionEditPageError {
    /// What was typed or ticked was refused, by the rules of posting.
    Fields(SolutionFieldsCode),
    /// The **Member** may not edit at all.
    Form(SolutionFormCode),
}

impl OutcomeCode for SolutionEditPageError {
    const KIND: OutcomeKind = OutcomeKind::Error;
}

/// Why what a form of a **Solution** holds was refused, posting one or editing it.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(untagged)]
pub enum SolutionFieldsCode {
    /// The name, the description or **Where to use it** breaks a rule.
    Text(SolutionTextCode),
    /// The choice of **Categories** breaks a rule.
    Categories(CategoriesCode),
    /// The **Tags** break a rule, or too many are new.
    Tags(TagsCode),
}

/// The rule the text of a **Solution** breaks, once cleaned.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub enum SolutionTextCode {
    /// The name is blank.
    #[serde(rename = "nombre")]
    BlankName,
    /// The name has over 120 characters.
    #[serde(rename = "nombre-largo")]
    NameTooLong,
    /// The description is blank.
    #[serde(rename = "descripcion")]
    BlankDescription,
    /// The description has over 5,000 characters.
    #[serde(rename = "descripcion-larga")]
    DescriptionTooLong,
    /// **Where to use it** holds a space or a control character. A blank one is none, and no
    /// refusal.
    #[serde(rename = "uso-espacios")]
    WhereToUseSpaces,
    /// **Where to use it** has a scheme other than `https`. One with no scheme is read as `https`.
    #[serde(rename = "uso-https")]
    WhereToUseNotHttps,
    /// **Where to use it** has a user name, with a password or not, before its host.
    #[serde(rename = "uso-credenciales")]
    WhereToUseCredentials,
    /// The host of **Where to use it** is an IP address.
    #[serde(rename = "uso-ip")]
    WhereToUseIpAddress,
    /// The host of **Where to use it** is no domain name with a dot, or what follows it is no port.
    #[serde(rename = "uso-dominio")]
    WhereToUseNotADomainName,
    /// **Where to use it** has over 200 characters, its scheme included.
    #[serde(rename = "uso-largo")]
    WhereToUseTooLong,
}

impl From<SolutionError> for SolutionTextCode {
    fn from(error: SolutionError) -> Self {
        match error {
            SolutionError::BlankName => Self::BlankName,
            SolutionError::NameTooLong => Self::NameTooLong,
            SolutionError::BlankDescription => Self::BlankDescription,
            SolutionError::DescriptionTooLong => Self::DescriptionTooLong,
            SolutionError::WhereToUse(error) => match error {
                WhereToUseError::SpaceOrControlCharacter => Self::WhereToUseSpaces,
                WhereToUseError::NotHttps => Self::WhereToUseNotHttps,
                WhereToUseError::Credentials => Self::WhereToUseCredentials,
                WhereToUseError::IpAddress => Self::WhereToUseIpAddress,
                WhereToUseError::NotADomainName => Self::WhereToUseNotADomainName,
                WhereToUseError::TooLong => Self::WhereToUseTooLong,
            },
        }
    }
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
    /// **Solution's** page that names no **Problem**, which is refused for that first. An **Image**
    /// they send for a **Solution** is refused with it too, on the edit page.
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
