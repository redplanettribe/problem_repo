use time::OffsetDateTime;

use crate::images::ImageKey;
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::{
    CapReached, CapsInForce, CategoryChoice, Hiding, ListedRemoval, NewTagCap, PostKind,
    PostNumber, PostingCap, Problem, ProblemText, Remover, StoredPosts, Tag, TagCapReached,
    TagRulings, Tags,
};

/// Whether a stored **Post**, of either kind, is in view or **Hidden**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostState {
    /// Anyone may see it.
    Shown,
    /// A maintainer took it out of view, as recorded.
    Hidden(Hiding),
}

/// What became of a **Problem** handed to [`ProblemRepository::post`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posting {
    /// It was stored, posted by the **Member**, and given a public number (ADR 0018).
    Posted {
        /// Its public number.
        number: i64,
        /// The site-wide cap it filled, if it filled one: posting is closed after it until
        /// the window rolls over.
        fills_site_cap: Option<PostingCap>,
    },
    /// Nothing was stored: the **Member** already posted a **Problem** with the same title and
    /// description, as stored, that is still on the site.
    AlreadyPosted(EarlierProblem),
    /// Nothing was stored: a cap in force refused it.
    CapReached(CapReached),
    /// Nothing was stored: the **Tags** it would create pass the **Member's** cap on new Tags.
    TagCapReached(TagCapReached),
    /// Nothing was stored: no **Member** has the id, as when they left the site a moment ago.
    NoMember,
}

/// The **Problem** a **Member** already posted with the same title and description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EarlierProblem {
    /// Its public number (ADR 0018).
    pub number: i64,
    /// When it was posted.
    pub posted_at: OffsetDateTime,
}

/// When each thing one set of caps counts was posted, as storage answers it: the **Problems**, or
/// the **Solutions**, which are counted apart, or the **Comments** under both, which are no posts
/// but are counted alike.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CountedPosts {
    /// Every post of the kind on the site, a **Hidden** one and a **Removed** one included.
    pub across_the_site: Vec<OffsetDateTime>,
    /// Those one **Member** posted, a **Hidden** one and a **Removed** one whose
    /// record still names them included.
    pub by_the_member: Vec<OffsetDateTime>,
}

impl CountedPosts {
    /// The posts as [`CapsInForce::judge`] weighs them.
    #[must_use]
    pub fn stored(&self) -> StoredPosts<'_> {
        StoredPosts {
            across_the_site: &self.across_the_site,
            by_the_member: &self.by_the_member,
        }
    }
}

/// What went with a **Problem** that was removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedProblem {
    /// How many **Comments** were under it, **Replies** and **Hidden** ones included, erased
    /// with it, each leaving a record of its own.
    pub comments: u64,
    /// How many **Votes** it held, deleted with it.
    pub votes: u64,
    /// How many **Reports** were about it or a **Comment** under it, deleted with it.
    pub reports: u64,
    /// The keys of the **Images** it held, whose rows were deleted with it and whose objects
    /// are deleted next.
    pub images: Vec<ImageKey>,
}

/// What became of a removal handed to [`ProblemRepository::remove`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removing {
    /// The **Problem** was deleted with its **Votes** and **Reports**, and its record stored.
    Removed(RemovedProblem),
    /// Nothing changed: the **Member** removing already removed it, and its record still names
    /// them, as when "Sí, eliminar" is pressed twice.
    AlreadyRemoved,
    /// Nothing changed: no **Problem** this remover may remove has the number.
    NoProblem,
    /// Nothing changed: no **Member** has the id, as when they left the site a moment ago.
    NoMember,
}

/// What the poster's edit form asks a **Problem** to become, every part of it judged.
#[derive(Debug, Clone, Copy)]
pub struct Revision<'a> {
    /// The title, description and **Place**, cleaned.
    pub text: &'a ProblemText,
    /// The **Categories** to file it under.
    pub categories: &'a CategoryChoice,
    /// The **Tags** to put on it, none included.
    pub tags: &'a Tags,
}

/// What became of an edit handed to [`ProblemRepository::edit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editing {
    /// The revision was written over what was stored, and the **Problem** marked edited.
    Edited,
    /// Nothing was written: the text, the **Categories** and the **Tags** are exactly what is
    /// stored.
    Unchanged,
    /// Nothing was written: what was typed breaks a rule, which the caller knows.
    Refused,
    /// Nothing was written: the **Member** posted another **Problem**, still on the site, with
    /// the same title and description; this is its number.
    Duplicate(i64),
    /// Nothing was written: the **Tags** it would create pass the **Member's** cap on new Tags.
    TagCapReached(TagCapReached),
    /// Nothing was written: the **Problem** is **Hidden**.
    Hidden,
    /// Nothing was written: no **Problem** the **Member** posted has the number.
    NoProblem,
    /// Nothing was written: no **Member** has the id, as when they left the site a moment ago.
    NoMember,
}

/// Where the **Posts** of either kind are kept, for what is the same whichever kind one is: a
/// **Problem** and a **Solution** are hidden and shown again alike, and the records of
/// **Removed** ones forget their posters alike. A **Post** is named by its kind and its public
/// number (ADR 0018), since each kind is numbered by itself.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait PostRepository {
    /// The state of `post`, or `None` when no **Post** of its kind has the number.
    async fn state(&self, post: PostNumber) -> Result<Option<PostState>, RepositoryError>;

    /// Records `hiding` on `post` unless it is already **Hidden**, and answers whether it did.
    /// The check and the write are one step, so two hides at once cannot both record. What
    /// hangs from the **Post** stays, the statements that a **Solution** addresses a
    /// **Problem** included.
    async fn hide(&self, post: PostNumber, hiding: &Hiding) -> Result<bool, RepositoryError>;

    /// Clears what was recorded when `post` was hidden, if it is **Hidden**, and answers
    /// whether it did.
    async fn unhide(&self, post: PostNumber) -> Result<bool, RepositoryError>;

    /// Clears the poster on the record of every **Removed** **Post** of `kind` posted before
    /// `posted_before`, and leaves those of the other kind alone. The records themselves stay:
    /// each keeps its number taken (ADR 0018) and is what the **Operator** shows of a removal.
    async fn forget_posters_before(
        &self,
        kind: PostKind,
        posted_before: OffsetDateTime,
    ) -> Result<(), RepositoryError>;
}

/// Where **Problems** are kept. A **Problem** is named by its public number (ADR 0018), as
/// the Operator names one.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait ProblemRepository {
    /// The slugs of every **Category** maintainers defined, in the list's order: what a
    /// choice of **Categories** is judged against.
    async fn category_slugs(&self) -> Result<Vec<String>, RepositoryError>;

    /// Stores `problem` as posted by the **Member** `posted_by`, filed under `categories` and
    /// carrying `tags`, unless they already posted one with the same title and description
    /// that is still on the site, a **Hidden** one included; the **Place** is not compared,
    /// nor how it is filed. When there are several, the latest is answered.
    ///
    /// A **Tag** nobody has used comes into being with the post, unique on its folded form; one
    /// that exists is reused, whatever spelling was typed, and keeps the display form it has.
    /// Of two posts at once with the same new Tag, one creates it and the other reuses it.
    ///
    /// When there is none, `caps` judge the post against every **Problem** posted after
    /// [`CapsInForce::counted_after`], across the site and by the Member, **Hidden** ones and
    /// the records of **Removed** ones included (ADR 0019, ADR 0022); a refused post stores
    /// nothing. A Removed Problem is no duplicate: only one still on the site is compared.
    /// Then `new_tags` judges the Tags of `tags` that do not exist against every Tag the Member
    /// created after [`NewTagCap::counted_after`], as the log of Tags created records them, and
    /// each Tag the post creates is logged, the Member and the time, never the Tag.
    ///
    /// The duplicate check, the counts and the insert are one step, serialised per **Member**,
    /// so two posts of the same **Problem** at once store one and a Member never exceeds their
    /// own caps. The site-wide caps may overshoot by the few Problems different Members land
    /// in the same instant.
    async fn post(
        &self,
        problem: &Problem,
        categories: &CategoryChoice,
        tags: &Tags,
        posted_by: MemberId,
        caps: &CapsInForce,
        new_tags: &NewTagCap,
    ) -> Result<Posting, RepositoryError>;

    /// When each **Problem** posted after `after` was posted, across the site and by the
    /// **Member** `member_id`, **Hidden** ones and the records of **Removed** ones included:
    /// what the posting caps count, read outside a post, so it locks nothing.
    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError>;

    /// Erases the **Problem** numbered `number`, if `remover` may remove it, at `removed_at`
    /// (ADR 0022): its row, its **Votes**, its **Reports**, every statement that a **Solution**
    /// addresses it, the rows of its **Images**, its links to its **Categories** and **Tags**, and
    /// every Tag no other post, of either kind, carries, a **Hidden** one counted, are deleted and its
    /// record, as
    /// [`RemovalRecord::new`](crate::problems::RemovalRecord::new) builds it, stored, in one
    /// step, so the number is never reused and nothing of its text is left. The objects of its
    /// Images are left to the caller, which answers their keys.
    ///
    /// A **Member** may remove only a **Problem** they posted, **Hidden** or not; a number
    /// whose record still names them answers [`Removing::AlreadyRemoved`]. A maintainer may
    /// remove any **Problem**, posted by a Member or by nobody.
    async fn remove(
        &self,
        number: i64,
        remover: Remover,
        removed_at: OffsetDateTime,
    ) -> Result<Removing, RepositoryError>;

    /// Writes `revision` over the title, description, **Place**, **Categories** and **Tags** of
    /// the **Problem** numbered `number`, and marks it edited at `edited_at`, moving its last
    /// change too (ADR 0022). No earlier version is kept.
    ///
    /// `revision` is `None` when what was typed breaks a rule. The checks run in this order, in
    /// one step that locks the **Problem**, and the first that fails answers: the **Member**
    /// `edited_by` posted it; it is not **Hidden**; there is a `revision`; it changes
    /// something, the Categories and the Tags compared as sets, a Tag by its folded form; and
    /// no other **Problem** they posted that is still on the site, a **Hidden** one included,
    /// has the same title and description; and the Tags it would create fit `new_tags`, as for
    /// a post. The **Place** is not compared for a duplicate, nor how a Problem is filed, and
    /// the Problem edited is not its own.
    ///
    /// A **Tag** nobody has used comes into being with the edit, and is logged, as with a post.
    /// A Tag the edit takes off the last post, of either kind, that carried it, a **Hidden** one counted,
    /// is deleted in the same step, since a Tag can hold a name; its creation stays logged.
    async fn edit(
        &self,
        number: i64,
        edited_by: MemberId,
        revision: Option<Revision<'_>>,
        edited_at: OffsetDateTime,
        new_tags: &NewTagCap,
    ) -> Result<Editing, RepositoryError>;

    /// Erases again the **Problem** `removal` names, which a restored database backup holds
    /// although it was removed after the backup was taken (ADR 0017): what
    /// [`ProblemRepository::remove`] deletes is deleted and its record, as
    /// [`RemovalRecord::again`](crate::problems::RemovalRecord::again) builds it, stored, in
    /// one step. A number already recorded, and one no **Problem** has, are left alone.
    /// Answers whether the Problem was erased again.
    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError>;

    /// Keeps every number up to `number` taken, so the next **Problem** posted takes a later
    /// one even when the database was restored from a backup that never held them (ADR 0018).
    /// Numbers already handed out past it are left as they are.
    async fn keep_numbers_taken_through(&self, number: i64) -> Result<(), RepositoryError>;
}

/// How many posts of each kind a maintainer's command on a **Tag** acted on, **Hidden** ones
/// counted: the Tags are one pool for both kinds (ADR 0027), and the maintainer reads both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaggedPosts {
    /// How many **Problems**.
    pub problems: u64,
    /// How many **Solutions**.
    pub solutions: u64,
}

/// Where the **Tags** themselves are kept: one pool for every kind of post (ADR 0027), with what
/// maintainers decided about them and the log of those created. Putting Tags on a post, and
/// taking them off, belongs to the repository of that kind of post.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait TagRepository {
    /// What maintainers decided about each of `typed`, and about each **Tag** one of them was
    /// merged into: whether it is refused, and the Tag it stands for. Read outside a post or an
    /// edit, as the list of **Categories** is.
    async fn rulings(&self, typed: &[Tag]) -> Result<TagRulings, RepositoryError>;

    /// Takes `tag` off every post that carries it, a **Hidden** one included, deletes its row,
    /// records its folded form as refused and rewrites the searched words of each post it was
    /// on, in one step, and answers how many posts of each kind it was on. A word no post
    /// carries is refused all the same. No post's edit mark moves: its poster did not edit.
    async fn refuse(&self, tag: &Tag) -> Result<TaggedPosts, RepositoryError>;

    /// Forgets the refusal of `tag`, if one was recorded, and answers whether one was. It puts
    /// the **Tag** back on no post.
    async fn allow(&self, tag: &Tag) -> Result<bool, RepositoryError>;

    /// Puts `into` in the place of `from` on every post that carries `from`, a **Hidden** one
    /// included, once on one that carried both, and answers how many posts of each kind carried
    /// `from`, in one step that also rewrites the searched words of every post that carries
    /// `into` after it. No post's edit mark moves.
    ///
    /// `into` is created with the display form given when a post carries `from` and it has no
    /// row, since a Tag no post carries has none; an existing one takes that display form, which
    /// is how a maintainer fixes the spelling of a **Tag**: `from` and `into` may fold alike.
    /// `from's` row, when they do not, is deleted.
    ///
    /// The merge is remembered: `from's` folded form stands for `into` from then on, and so does
    /// every folded form that stood for `from`; `into` itself stands for nothing else any more.
    async fn merge(&self, from: &Tag, into: &Tag) -> Result<TaggedPosts, RepositoryError>;

    /// Deletes from the log of **Tags** created every row of a creation at or before `before`,
    /// which no cap counts any more.
    async fn forget_creations_before(&self, before: OffsetDateTime) -> Result<(), RepositoryError>;

    /// Deletes every **Tag** no post carries, a **Hidden** one counted, and answers how many:
    /// what a post's, an edit's or a removal's own step did not delete, as after a release
    /// rolled back to, or removals reapplied after a restore.
    async fn delete_unused(&self) -> Result<u64, RepositoryError>;
}

/// The **Problem** a **Vote** was cast on or withdrawn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VotedProblem {
    /// Its public number (ADR 0018).
    pub number: i64,
    /// Its title, as stored, which the slug of its address is derived from.
    pub title: String,
}

/// What became of a **Vote** handed to the port that keeps those on **Problems**, on **Solutions**
/// or on **Comments**. The answer names a post as `P`: [`VoteRepository`] for a **Problem's**. That
/// about a **Comment** names nothing, so its `P` is `()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Voting<P> {
    /// The **Member** now holds a **Vote** there, or now holds none, whether or not they already
    /// did.
    Done(P),
    /// Nothing changed: nothing anyone can see has the number, as when it is **Hidden**.
    NotFound,
    /// Nothing changed: no **Member** has the id, as when they left the site a moment ago.
    NoMember,
}

/// How many **Votes** of a **Member** a maintainer's command removed, on **Posts** of each kind and
/// on **Comments**, **Hidden** ones counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemovedVotes {
    /// How many on **Problems**.
    pub on_problems: u64,
    /// How many on **Solutions**.
    pub on_solutions: u64,
    /// How many on **Comments**.
    pub on_comments: u64,
}

/// Where the **Votes** on **Problems** are kept, and where all of a **Member's**, whatever they are
/// on, are removed. A **Problem** is named by its public number (ADR 0018).
///
/// Casting and withdrawing are one step each, which acts only on a **Problem** anyone can see, so
/// a **Hidden** one answers [`Voting::NotFound`], even to the **Member** it is **posted by**.
/// Removing every **Vote** of a **Member** reaches those on **Solutions** and on **Comments** too,
/// since the maintainer's command takes all of them or none (specs #402 and #516).
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait VoteRepository {
    /// Stores a **Vote** by the **Member** `member_id` on the **Problem** numbered `number`,
    /// cast at `cast_at`, unless they already hold one, which is left as it was.
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        cast_at: OffsetDateTime,
    ) -> Result<Voting<VotedProblem>, RepositoryError>;

    /// Deletes the **Vote** of the **Member** `member_id` on the **Problem** numbered
    /// `number`, if they hold one.
    async fn withdraw(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Voting<VotedProblem>, RepositoryError>;

    /// Deletes every **Vote** the **Member** `member_id` holds, on every **Problem**, every
    /// **Solution** and every **Comment**, **Hidden** ones included, in one step, and answers how
    /// many it deleted on each.
    async fn remove_every_vote_of(
        &self,
        member_id: MemberId,
    ) -> Result<RemovedVotes, RepositoryError>;
}
