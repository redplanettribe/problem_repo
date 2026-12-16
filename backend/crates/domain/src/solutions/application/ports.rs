use time::OffsetDateTime;
use uuid::Uuid;

use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::application::CountedPosts;
use crate::problems::{CapReached, CapsInForce, PostingCap};
use crate::solutions::{RepositoryAddress, RepositoryHost, SolutionText};

/// A public **Repository**, as its host describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicRepository {
    /// The host it is on.
    pub host: RepositoryHost,
    /// The host's numeric id for it. With the host it is the **Repository's** identity, since
    /// nothing else survives a rename (ADR 0025).
    pub host_repository_id: i64,
    /// Its canonical path: the one it has now, in the host's own capitals, whatever the path it
    /// was asked for by.
    pub path: String,
    /// The SPDX id of the licence the host detects, if it detects one.
    pub licence: Option<String>,
}

/// What became of asking a host for a **Repository**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostAnswer {
    /// The **Repository** is public.
    Public(PublicRepository),
    /// There is no public **Repository** there. A missing one and a private one are alike,
    /// since a host does not tell them apart to a stranger.
    NoPublicRepository,
    /// The host could not answer, which says nothing of the **Repository**.
    CouldNotAnswer,
}

/// The hosts **Repositories** are on, each asked for what it knows of one (ADR 0025).
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait RepositoryHosts {
    /// Asks the host of `address` for the **Repository** there. A renamed one answers under its
    /// old path too, with the path it has now.
    async fn ask(&self, address: &RepositoryAddress) -> HostAnswer;
}

/// The **Problem** a **Member** proposes a **Solution** for, as far as its address on the site
/// needs it (ADR 0018).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalProblem {
    /// Its public number.
    pub number: i64,
    /// Its title, which the slug of its address is derived from.
    pub title: String,
}

/// A check of a **Repository** a **Member** asks for, before its host is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRepositoryCheck {
    /// The id its row gets.
    pub id: Uuid,
    /// The **Member** who asks for it, the only one its answer serves.
    pub member_id: MemberId,
    /// Where the **Repository** is, read from what the **Member** typed.
    pub address: RepositoryAddress,
    /// When it was asked for.
    pub checked_at: OffsetDateTime,
}

/// What became of beginning a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckBeginning {
    /// It is stored and counted, so its host may be asked.
    Begun,
    /// The **Member's** checks are used up. Nothing is stored.
    CapReached(CapReached),
    /// The **Member** left the site. Nothing is stored.
    NoMember,
}

/// A check that found its **Repository** public.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicCheck {
    /// What the host answered.
    pub repository: PublicRepository,
    /// When the check was asked for.
    pub checked_at: OffsetDateTime,
}

/// Where the checks of **Repositories** are kept, each with the **Member** it answered, beside
/// the **Problems** a **Solution** may be proposed for (spec #333, "The Repository check").
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait RepositoryCheckRepository {
    /// The **Problem** numbered `number`, if anyone can see it: a **Hidden** one is none, even
    /// to its poster.
    async fn visible_problem(
        &self,
        number: i64,
    ) -> Result<Option<ProposalProblem>, RepositoryError>;

    /// Stores `check` with no answer yet, unless `caps` refuse one more beside the checks of
    /// the same **Member** stored after [`CapsInForce::counted_after`]. Counting and storing
    /// are one step, so two checks at once cannot both take the last place.
    async fn begin(
        &self,
        check: &NewRepositoryCheck,
        caps: &CapsInForce,
    ) -> Result<CheckBeginning, RepositoryError>;

    /// When each check of `member_id` stored after `after` was asked for: what their cap
    /// counts, read outside a check, so it locks nothing.
    async fn counted_checks(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<Vec<OffsetDateTime>, RepositoryError>;

    /// Keeps what the host answered to the check `check_id`, that `repository` is public, and
    /// answers whether the check is still stored: it goes with its **Member**.
    async fn keep_answer(
        &self,
        check_id: Uuid,
        repository: &PublicRepository,
    ) -> Result<bool, RepositoryError>;

    /// The latest check of `member_id` asked for after `after` that found the **Repository** at
    /// `address` public, if there is one. A renamed **Repository** is found by the path it was
    /// asked for by and by the one it has now, without regard to capitals.
    async fn latest_public(
        &self,
        member_id: MemberId,
        address: &RepositoryAddress,
        after: OffsetDateTime,
    ) -> Result<Option<PublicCheck>, RepositoryError>;

    /// Deletes every check asked for at or before `checked_at_or_before`.
    async fn delete_checks(
        &self,
        checked_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;
}

/// A **Solution** a **Member** posts, with the statement that it addresses the **Problem** they
/// propose it for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSolution {
    /// The id its row gets.
    pub id: Uuid,
    /// Its **Repository**, as its host described it and never as a form did.
    pub repository: PublicRepository,
    /// What the **Member** typed, cleaned and held to its rules.
    pub text: SolutionText,
    /// The **Member** it is posted by, who also says that it addresses the **Problem**.
    pub posted_by: MemberId,
    /// When it is posted, and the statement made.
    pub posted_at: OffsetDateTime,
}

/// The **Solution** a **Repository** already is, beside the **Problem** it is proposed for
/// again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingSolution {
    /// Its public number (ADR 0018).
    pub number: i64,
    /// Whether a maintainer hid it.
    pub hidden: bool,
    /// The statement that it addresses the **Problem**, if somebody made it.
    pub statement: Option<AddressStatement>,
}

/// That a **Solution** addresses a **Problem**, as a **Member** said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddressStatement {
    /// The **Member** who said it, or `None` once they left the site. Never shown.
    pub said_by: Option<MemberId>,
    /// When they said it.
    pub said_at: OffsetDateTime,
}

/// What became of posting a **Solution**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolutionPosting {
    /// It and the statement are stored.
    Posted {
        /// The public number it took.
        number: i64,
        /// The site-wide cap it filled, if it filled one: posting **Solutions** is closed
        /// after it until the window rolls over.
        fills_site_cap: Option<PostingCap>,
    },
    /// Its **Repository** is a **Solution** already. Nothing is stored.
    AlreadyASolution(ExistingSolution),
    /// A cap in force refused it. Nothing is stored.
    CapReached(CapReached),
    /// No **Problem** anyone can see has the number any more. Nothing is stored.
    NoProblem,
    /// The **Member** left the site. Nothing is stored.
    NoMember,
}

/// Where **Solutions** are kept, with the **Problems** each addresses.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait SolutionRepository {
    /// The **Solution** whose **Repository** is `repository`, by its host and the host's numeric
    /// id alone, a **Hidden** one included, beside the **Problem** numbered `problem`.
    async fn with_repository(
        &self,
        repository: &PublicRepository,
        problem: i64,
    ) -> Result<Option<ExistingSolution>, RepositoryError>;

    /// Stores `solution` and the statement that it addresses the **Problem** numbered `problem`,
    /// both or neither, unless its **Repository** is a **Solution** already or nobody can see the
    /// **Problem**. Of two posts of one **Repository** at once, one is stored and the other
    /// answers with it.
    ///
    /// When it is a new one, `caps` judge the post against every **Solution** posted after
    /// [`CapsInForce::counted_after`], across the site and by the **Member**, **Hidden** ones
    /// and the records of **Removed** ones included, and no **Problem** (ADR 0019). The counts
    /// and the insert are one step, serialised per **Member**, so a Member never exceeds their
    /// own caps; the site-wide caps may overshoot by the few Solutions different Members land
    /// in the same instant.
    async fn post(
        &self,
        solution: &NewSolution,
        problem: i64,
        caps: &CapsInForce,
    ) -> Result<SolutionPosting, RepositoryError>;

    /// When each **Solution** posted after `after` was posted, across the site and by the
    /// **Member** `member_id`, **Hidden** ones and the records of **Removed** ones included:
    /// what the posting caps count, read outside a post, so it locks nothing.
    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError>;
}
