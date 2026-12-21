use time::OffsetDateTime;
use uuid::Uuid;

use crate::images::ImageKey;
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::application::{CountedPosts, Voting};
use crate::problems::{
    CapReached, CapsInForce, CategoryChoice, Hiding, ListedRemoval, NewTagCap, PostingCap, Problem,
    Remover, TagCapReached, Tags,
};
use crate::solutions::{
    AddressStatement, RepositoryAddress, RepositoryHost, SolutionText, WithdrawalRefusal,
};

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
    /// The host was asked, or the attempt to reach it failed, and it could not answer, which
    /// says nothing of the **Repository**.
    CouldNotAnswer,
    /// The host was not asked, as while its limit is spent: no request left the site.
    NotAsked,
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

/// A **Solution** on the site, as far as its address there needs it (ADR 0018).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSolution {
    /// Its public number, its own and not a **Problem's**.
    pub number: i64,
    /// Its name as stored, which the slug of its address is derived from.
    pub name: String,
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

    /// Deletes the check `check_id`, whose host was not asked after all, so no cap counts it. One
    /// that went with its **Member** meanwhile is no error.
    async fn delete_check(&self, check_id: Uuid) -> Result<(), RepositoryError>;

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

/// What the form of a **Solution** gives it, every part of it judged: what posting stores and an
/// edit writes over what was stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolutionContent {
    /// The name, the description and **Where to use it**, cleaned.
    pub text: SolutionText,
    /// The **Categories** to file it under, its own and not those of a **Problem** it addresses.
    pub categories: CategoryChoice,
    /// The **Tags** to put on it, none included.
    pub tags: Tags,
}

/// A **Solution** a **Member** posts, with the statement that it addresses the **Problem** they
/// propose it for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSolution {
    /// The id its row gets.
    pub id: Uuid,
    /// Its **Repository**, as its host described it and never as a form did.
    pub repository: PublicRepository,
    /// What the **Member** typed and ticked.
    pub content: SolutionContent,
    /// The **Member** it is posted by, who also says that it addresses the **Problem**.
    pub posted_by: MemberId,
    /// When it is posted, and the statement made.
    pub posted_at: OffsetDateTime,
}

/// The **Solution** a **Repository** already is, beside the **Problem** it is proposed for
/// again, if it is proposed for one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingSolution {
    /// Its number and name.
    pub solution: NamedSolution,
    /// Whether a maintainer hid it.
    pub hidden: bool,
    /// The statement that it addresses the **Problem**, if there is one and somebody made it.
    pub statement: Option<AddressStatement>,
}

/// A **Member** saying that a **Solution** already on the site addresses a **Problem**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewAddressStatement {
    /// The public number of the **Solution**.
    pub solution: i64,
    /// The public number of the **Problem**.
    pub problem: i64,
    /// The **Member** who says it.
    pub said_by: MemberId,
    /// When they say it.
    pub said_at: OffsetDateTime,
}

/// What became of saying that a **Solution** addresses a **Problem**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Addressing {
    /// The statement is stored, and logged for the cap.
    Said,
    /// It was said already, by this statement. Nothing is stored.
    AlreadySaid(AddressStatement),
    /// The **Member's** cap on statements refused it. Nothing is stored.
    CapReached(CapReached),
    /// No **Solution** anyone can see has the number. Nothing is stored.
    NoSolution,
    /// No **Problem** anyone can see has the number any more. Nothing is stored.
    NoProblem,
    /// The **Member** left the site. Nothing is stored.
    NoMember,
}

/// What became of withdrawing a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Withdrawal {
    /// Nobody says any more that the **Solution** addresses the **Problem**, whether the
    /// statement was deleted now or there was none.
    Withdrawn,
    /// The statement stays.
    Refused(WithdrawalRefusal),
    /// No **Solution** anyone can see has the number. Nothing changed.
    NoSolution,
    /// The **Member** left the site. Nothing changed.
    NoMember,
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
    /// The **Tags** it would create pass the **Member's** cap on new Tags. Nothing is stored.
    TagCapReached(TagCapReached),
    /// No **Problem** anyone can see has the number any more. Nothing is stored.
    NoProblem,
    /// The **Member** left the site. Nothing is stored.
    NoMember,
}

/// What became of posting a **Solution** with a new **Problem**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostingWithNewProblem {
    /// Both are stored, with the statement that the one addresses the other.
    Posted {
        /// The public number the **Solution** took.
        solution: i64,
        /// The site-wide cap on **Solutions** it filled, if it filled one.
        fills_solution_cap: Option<PostingCap>,
        /// The public number the **Problem** took.
        problem: i64,
        /// The site-wide cap on **Problems** it filled, if it filled one.
        fills_problem_cap: Option<PostingCap>,
    },
    /// The **Repository** is a **Solution** already. Nothing is stored.
    AlreadyASolution(ExistingSolution),
    /// A cap on **Solutions** refused both. Nothing is stored.
    SolutionCapReached(CapReached),
    /// The **Member** already posted the **Problem**, which has this number. Nothing is stored.
    ProblemAlreadyPosted(i64),
    /// A cap on **Problems** refused both. Nothing is stored.
    ProblemCapReached(CapReached),
    /// The **Tags** they would create pass the **Member's** cap on new Tags. Nothing is stored.
    TagCapReached(TagCapReached),
    /// The **Member** left the site. Nothing is stored.
    NoMember,
}

/// What became of an edit handed to [`SolutionRepository::edit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolutionEditing {
    /// The content was written over what was stored, and the **Solution** marked edited.
    Edited,
    /// Nothing was written: the text, the **Categories** and the **Tags** are exactly what is
    /// stored.
    Unchanged,
    /// Nothing was written: what was typed breaks a rule, which the caller knows.
    Refused,
    /// Nothing was written: the **Tags** it would create pass the **Member's** cap on new Tags.
    TagCapReached(TagCapReached),
    /// Nothing was written: the **Solution** is **Hidden**.
    Hidden,
    /// Nothing was written: no **Solution** the **Member** posted has the number.
    NoSolution,
    /// Nothing was written: the **Member** left the site.
    NoMember,
}

/// Whether a stored **Solution** is in view or **Hidden**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolutionState {
    /// Anyone may see it.
    Shown,
    /// A maintainer took it out of view, as recorded.
    Hidden(Hiding),
}

/// What went with a **Solution** that was removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedSolution {
    /// How many **Votes** it held, deleted with it.
    pub votes: u64,
    /// How many statements said that it addresses a **Problem**, a **Hidden** one included,
    /// deleted with it whoever made them.
    pub statements: u64,
    /// How many **Reports** were about it, deleted with it.
    pub reports: u64,
    /// The keys of the **Images** it held, whose rows were deleted with it and whose objects
    /// are deleted next.
    pub images: Vec<ImageKey>,
}

/// What became of a removal handed to [`SolutionRepository::remove`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolutionRemoving {
    /// The **Solution** was deleted with its **Votes**, statements, **Reports** and **Images**,
    /// and its record stored.
    Removed(RemovedSolution),
    /// Nothing changed: the **Member** removing already removed it, and its record still names
    /// them, as when "Sí, eliminar" is pressed twice.
    AlreadyRemoved,
    /// Nothing changed: no **Solution** this remover may remove has the number.
    NoSolution,
    /// Nothing changed: the **Member** left the site.
    NoMember,
}

/// Where **Solutions** are kept, with the **Problems** each addresses.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait SolutionRepository {
    /// The slugs of every **Category** maintainers defined, in the list's order: the one list a
    /// **Problem** and a **Solution** choose from.
    async fn category_slugs(&self) -> Result<Vec<String>, RepositoryError>;

    /// The **Solution** whose **Repository** is `repository`, by its host and the host's numeric
    /// id alone, a **Hidden** one included, beside the **Problem** numbered `problem`, or beside
    /// none.
    async fn with_repository(
        &self,
        repository: &PublicRepository,
        problem: Option<i64>,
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
    ///
    /// Last, `new_tags` judges the **Tags** it carries that do not exist against every Tag the
    /// **Member** created after [`NewTagCap::counted_after`], on a **Problem** or a **Solution**:
    /// there is one pool of Tags and one log of those created, and both are written as
    /// [`ProblemRepository::post`](crate::problems::application::ProblemRepository::post) writes
    /// them. A refused post creates no Tag and logs none.
    async fn post(
        &self,
        solution: &NewSolution,
        problem: i64,
        caps: &CapsInForce,
        new_tags: &NewTagCap,
    ) -> Result<SolutionPosting, RepositoryError>;

    /// The number of the latest **Problem** `posted_by` posted with the title and the description
    /// of `problem` that is still on the site, a **Hidden** one included: the one
    /// [`ProblemRepository::post`](crate::problems::application::ProblemRepository::post) would
    /// answer as already posted.
    async fn problem_already_posted(
        &self,
        posted_by: MemberId,
        problem: &Problem,
    ) -> Result<Option<i64>, RepositoryError>;

    /// Stores `solution`, `problem` as posted by the same **Member**, and the statement that the
    /// one addresses the other: all or nothing, Tags and their log included. The **Problem** is
    /// filed under the **Categories** of `solution` and carries its **Tags**.
    ///
    /// The checks run in this order, in one step serialised per **Member**, and the first that
    /// fails answers: the **Repository** is no **Solution** already, looked for as
    /// [`SolutionRepository::post`] does, beside the **Problem** the Member already posted with
    /// the same title and description, if there is one; `caps` let one more **Solution** in; the
    /// Member posted no such **Problem**; `caps` let one more **Problem** in, each kind counted
    /// apart; and the Tags that do not exist, created once for both posts, fit `new_tags`.
    async fn post_with_new_problem(
        &self,
        solution: &NewSolution,
        problem: &Problem,
        caps: &CapsInForce,
        new_tags: &NewTagCap,
    ) -> Result<PostingWithNewProblem, RepositoryError>;

    /// Writes `content` over the name, the description, **Where to use it**, the **Categories** and
    /// the **Tags** of the **Solution** numbered `number`, and marks it edited at `edited_at`, moving its last change too (ADR
    /// 0022). Its **Repository** stays as the host described it, and no earlier version is kept.
    ///
    /// `content` is `None` when what was typed breaks a rule. The checks run in this order, in one
    /// step that locks the **Solution**, and the first that fails answers: the **Member**
    /// `edited_by` posted it; it is not **Hidden**; there is a `content`; it changes something, the
    /// Categories and the Tags compared as sets, a Tag by its folded form; and the Tags it would
    /// create fit `new_tags`, as for a post.
    ///
    /// A **Tag** the edit takes off the last post that carried it, of either kind and a **Hidden**
    /// one counted, is deleted in the same step, as for a **Problem**.
    async fn edit(
        &self,
        number: i64,
        edited_by: MemberId,
        content: Option<&SolutionContent>,
        edited_at: OffsetDateTime,
        new_tags: &NewTagCap,
    ) -> Result<SolutionEditing, RepositoryError>;

    /// The state of the **Solution** numbered `number`, or `None` when no **Solution** has it.
    async fn state(&self, number: i64) -> Result<Option<SolutionState>, RepositoryError>;

    /// Records `hiding` on the **Solution** numbered `number` unless it is already **Hidden**,
    /// and answers whether it did. The check and the write are one step, so two hides at once
    /// cannot both record. The statements that it addresses a **Problem** stay.
    async fn hide(&self, number: i64, hiding: &Hiding) -> Result<bool, RepositoryError>;

    /// Clears what was recorded when the **Solution** numbered `number` was hidden, if it is
    /// **Hidden**, and answers whether it did.
    async fn unhide(&self, number: i64) -> Result<bool, RepositoryError>;

    /// Erases the **Solution** numbered `number`, if `remover` may remove it, at `removed_at` (ADR
    /// 0022): its row, its **Votes**, every statement that it addresses a **Problem**, whoever made
    /// it, its **Reports**, its links to its **Categories** and **Tags**, every Tag no other post carries,
    /// and the rows of its **Images**, whose keys it answers, are deleted and its record, as
    /// [`RemovalRecord::new`](crate::problems::RemovalRecord::new) builds it, stored, in one step,
    /// so the number is never reused and nothing of its content is left. The record does not hold
    /// its **Repository**, which may be posted again at once.
    ///
    /// A **Member** may remove only a **Solution** they posted, **Hidden** or not; a number whose
    /// record still names them answers [`SolutionRemoving::AlreadyRemoved`]. A maintainer may
    /// remove any **Solution**, posted by a Member or by nobody.
    async fn remove(
        &self,
        number: i64,
        remover: Remover,
        removed_at: OffsetDateTime,
    ) -> Result<SolutionRemoving, RepositoryError>;

    /// Erases again the **Solution** `removal` names, which a restored database backup holds
    /// although it was removed after the backup was taken (ADR 0017): what
    /// [`SolutionRepository::remove`] deletes is deleted and its record, as
    /// [`RemovalRecord::again`](crate::problems::RemovalRecord::again) builds it, stored, in one
    /// step. A number already recorded, and one no **Solution** has, are left alone. Answers
    /// whether the Solution was erased again.
    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError>;

    /// Keeps every number up to `number` taken, so the next **Solution** posted takes a later
    /// one even when the database was restored from a backup that never held them (ADR 0018).
    /// Numbers already handed out past it are left as they are, and so are those of **Problems**.
    async fn keep_numbers_taken_through(&self, number: i64) -> Result<(), RepositoryError>;

    /// Clears the poster on the record of every **Removed** **Solution** posted before
    /// `posted_before`. The records themselves stay, and each keeps its number taken (ADR 0018).
    async fn forget_posters_before(
        &self,
        posted_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;

    /// When each **Solution** posted after `after` was posted, across the site and by the
    /// **Member** `member_id`, **Hidden** ones and the records of **Removed** ones included:
    /// what the posting caps count, read outside a post, so it locks nothing.
    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError>;

    /// Stores `statement` and logs when it was made, both or neither, unless it was said
    /// already or nobody can see the **Solution** or the **Problem**.
    ///
    /// `caps` judge it against the log of the **Member's** statements made after
    /// [`CapsInForce::counted_after`], which keeps one withdrawn since and never holds one made
    /// by posting a **Solution**. The count and the insert are one step, serialised per
    /// **Member**, so they never exceed their cap.
    async fn say_it_addresses(
        &self,
        statement: &NewAddressStatement,
        caps: &CapsInForce,
    ) -> Result<Addressing, RepositoryError>;

    /// When each statement of `member_id` logged after `after` was made: what their cap counts,
    /// read outside a statement, so it locks nothing.
    async fn counted_statements(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<Vec<OffsetDateTime>, RepositoryError>;

    /// Deletes the statement that the **Solution** numbered `solution` addresses the **Problem**
    /// numbered `problem`, if [`AddressStatement::may_be_withdrawn_by`] lets `member_id`. The log
    /// keeps that it was made. Counting the **Solution's** statements and deleting one are one
    /// step, so two withdrawn at once never leave it with none.
    async fn withdraw_statement(
        &self,
        member_id: MemberId,
        solution: i64,
        problem: i64,
    ) -> Result<Withdrawal, RepositoryError>;

    /// Deletes the statement that the **Solution** numbered `solution` addresses the **Problem**
    /// numbered `problem`, whoever made it, either of them **Hidden** or not, and even when it is
    /// the Solution's last, and answers whether there was one. The log keeps that it was made.
    async fn delete_statement(&self, solution: i64, problem: i64) -> Result<bool, RepositoryError>;

    /// Deletes from the log every statement made at or before `said_at_or_before`. The
    /// statements themselves stay.
    async fn delete_logged_statements(
        &self,
        said_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;
}

/// Where the **Votes** on **Solutions** are kept, apart from those on **Problems**. A
/// **Solution** is named by its public number (ADR 0018).
///
/// Each method is one step that acts only on a **Solution** anyone can see, so a **Hidden** one
/// answers [`Voting::NoPost`], even to the **Member** it is **posted by**.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait SolutionVoteRepository {
    /// Stores a **Vote** by the **Member** `member_id` on the **Solution** numbered `number`,
    /// cast at `cast_at`, unless they already hold one, which is left as it was.
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        cast_at: OffsetDateTime,
    ) -> Result<Voting<NamedSolution>, RepositoryError>;

    /// Deletes the **Vote** of the **Member** `member_id` on the **Solution** numbered
    /// `number`, if they hold one.
    async fn withdraw(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Voting<NamedSolution>, RepositoryError>;
}
