//! Handwritten in-memory fakes of the ports, for the use cases' unit tests, and the Members
//! and the Problem the tests of a **Vote** share.

// The shared fixtures set up what a test needs, and a failure there is the test's failure.
#![allow(clippy::unwrap_used)]

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use pollster::block_on;
use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{
    CountedPosts, EarlierProblem, Editing, PostRepository, PostState, Posting, ProblemRepository,
    RemovedProblem, RemovedVotes, Removing, Revision, TagRepository, TaggedPosts, VoteRepository,
    VotedProblem, Voting,
};
use super::post_problem::{PostProblemError, PostingRequest, ProblemPosted, post_problem};
use super::vote_request::VoteRequest;
use crate::images::ImageKey;
use crate::members::application::RepositoryError;
use crate::members::application::fakes::{InMemoryMembers, InMemoryOperator, NOW, address, member};
use crate::members::{Block, Member, MemberId};
use crate::problems::{
    CapsInForce, CategoryChoice, Hiding, ListedRemoval, NewTagCap, PostKind, PostNumber, Problem,
    RemovalRecord, Remover, Tag, TagCapReached, TagRulings, Tags,
};
use crate::reports::ReportReason;
use crate::text::fold_all;

/// A **Problem** a **Member** posted, as the fake keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub number: i64,
    pub problem: Problem,
    /// The slugs of the **Categories** it is filed under, in the list's order.
    pub categories: Vec<String>,
    /// The display forms of the **Tags** it carries, as they were handed over.
    pub tags: Vec<String>,
    pub posted_by: MemberId,
}

/// The slugs of the **Categories** the fake knows, in the list's order: the site's twelve.
pub const CATEGORIES: [&str; 12] = [
    "movilidad",
    "seguridad",
    "basura",
    "servicios-basicos",
    "espacio-publico",
    "salud",
    "educacion",
    "medio-ambiente",
    "tramites",
    "economia",
    "comunidad",
    "otro",
];

/// The rows of the **Tags** and the log of those created, as the repository of either kind of post
/// keeps them.
#[derive(Default)]
pub struct TagRows {
    /// The folded form of each **Tag** that has a row.
    pub folded: RefCell<BTreeSet<String>>,
    /// The log of **Tags** created: who created one, and when.
    pub creations: RefCell<Vec<(MemberId, OffsetDateTime)>>,
}

impl TagRows {
    /// Whether the **Tags** of `tags` the cap counts that have no row fit `cap` for
    /// `member_id`; if so, gives each a row and logs it as created by them at `now`, and gives
    /// a row, logging nothing, to each Tag reached by a merge that has none.
    pub fn create(
        &self,
        tags: &Tags,
        member_id: MemberId,
        cap: &NewTagCap,
        now: OffsetDateTime,
    ) -> Result<(), TagCapReached> {
        let new: Vec<String> = tags
            .countable()
            .map(Tag::folded)
            .filter(|folded| !self.folded.borrow().contains(*folded))
            .map(str::to_owned)
            .collect();
        let created: Vec<_> = self
            .creations
            .borrow()
            .iter()
            .filter(|(by, at)| *by == member_id && *at > cap.counted_after())
            .map(|(_, at)| *at)
            .collect();
        cap.judge(&created, new.len())?;
        let mut rows = self.folded.borrow_mut();
        rows.extend(tags.as_slice().iter().map(|tag| tag.folded().to_owned()));
        let mut log = self.creations.borrow_mut();
        log.extend(new.iter().map(|_| (member_id, now)));
        Ok(())
    }
}

/// The state of each **Post**, of either kind, and the records of the **Removed** ones, kept in
/// memory. It can be told to fail.
#[derive(Default)]
pub struct InMemoryPosts {
    states: RefCell<Vec<(PostNumber, PostState)>>,
    records: RefCell<Vec<RemovalRecord>>,
    failing: Cell<bool>,
}

impl InMemoryPosts {
    /// Keeps `post` in `state`.
    pub fn with_post(self, post: PostNumber, state: PostState) -> Self {
        self.states.borrow_mut().push((post, state));
        self
    }

    /// Keeps `record`, which a **Removed** **Post** left.
    pub fn with_record(self, record: RemovalRecord) -> Self {
        self.records.borrow_mut().push(record);
        self
    }

    /// Every **Post** and its state, in the order they were kept.
    pub fn states(&self) -> Vec<(PostNumber, PostState)> {
        self.states.borrow().clone()
    }

    /// The record of every **Removed** **Post**, in the order they were kept.
    pub fn records(&self) -> Vec<RemovalRecord> {
        self.records.borrow().clone()
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    fn check(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }

    /// Moves `post` from a state `from` accepts to `to`, and answers whether it did.
    fn change(&self, post: PostNumber, from: impl Fn(&PostState) -> bool, to: PostState) -> bool {
        let mut states = self.states.borrow_mut();
        let stored = states
            .iter_mut()
            .find(|(kept, state)| *kept == post && from(state));
        stored.map(|(_, state)| *state = to).is_some()
    }
}

impl PostRepository for InMemoryPosts {
    async fn state(&self, post: PostNumber) -> Result<Option<PostState>, RepositoryError> {
        self.check()?;
        let states = self.states.borrow();
        let stored = states.iter().find(|(kept, _)| *kept == post);
        Ok(stored.map(|(_, state)| state.clone()))
    }

    async fn hide(&self, post: PostNumber, hiding: &Hiding) -> Result<bool, RepositoryError> {
        self.check()?;
        let shown = |state: &PostState| *state == PostState::Shown;
        Ok(self.change(post, shown, PostState::Hidden(hiding.clone())))
    }

    async fn unhide(&self, post: PostNumber) -> Result<bool, RepositoryError> {
        self.check()?;
        let hidden = |state: &PostState| matches!(state, PostState::Hidden(_));
        Ok(self.change(post, hidden, PostState::Shown))
    }

    async fn forget_posters_before(
        &self,
        kind: PostKind,
        posted_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.check()?;
        for record in self.records.borrow_mut().iter_mut() {
            if record.kind() == kind && record.posted_at() < posted_before {
                record.forget_poster();
            }
        }
        Ok(())
    }
}

/// The state of each **Problem**, by number, the ones **Members** posted, the **Votes**,
/// **Reports** and **Images** on them and the records of the **Removed** ones, kept in memory. It can be told
/// to fail, and that a **Member** left the site.
#[derive(Default)]
pub struct InMemoryProblems {
    states: RefCell<BTreeMap<i64, PostState>>,
    posts: RefCell<Vec<Post>>,
    votes: RefCell<Vec<(i64, MemberId)>>,
    /// Held, as those on **Comments** are, only for the removal of a **Member's**, which takes those
    /// of every kind.
    votes_on_solutions: RefCell<Vec<(i64, MemberId)>>,
    votes_on_comments: RefCell<Vec<(i64, MemberId)>>,
    reports: RefCell<Vec<i64>>,
    records: RefCell<Vec<RemovalRecord>>,
    /// The key of each **Image**, by the number of the **Problem** it is on.
    images: RefCell<Vec<(i64, ImageKey)>>,
    edited: RefCell<BTreeMap<i64, OffsetDateTime>>,
    tag_rows: TagRows,
    /// The folded forms refused.
    refused_tags: RefCell<BTreeSet<String>>,
    /// The display form of the **Tag** each folded form stands for, by a merge.
    merged_tags: RefCell<BTreeMap<String, String>>,
    departed: RefCell<Vec<MemberId>>,
    numbers_taken_through: Cell<i64>,
    failing: Cell<bool>,
}

impl InMemoryProblems {
    /// Keeps a **Problem** numbered `number` in `state`.
    pub fn with_problem(self, number: i64, state: PostState) -> Self {
        self.states.borrow_mut().insert(number, state);
        self
    }

    /// Forgets the **Member** `member_id`, as leaving the site does.
    pub fn without_member(self, member_id: MemberId) -> Self {
        self.departed.borrow_mut().push(member_id);
        self
    }

    /// Keeps a **Vote** by `member_id` on the **Problem** numbered `number`, whatever its
    /// state.
    pub fn with_vote(self, number: i64, member_id: MemberId) -> Self {
        self.votes.borrow_mut().push((number, member_id));
        self
    }

    /// Keeps a **Vote** by `member_id` on the **Solution** numbered `number`.
    pub fn with_vote_on_solution(self, number: i64, member_id: MemberId) -> Self {
        self.votes_on_solutions
            .borrow_mut()
            .push((number, member_id));
        self
    }

    /// Keeps a **Vote** by `member_id` on the **Comment** numbered `number`.
    pub fn with_vote_on_comment(self, number: i64, member_id: MemberId) -> Self {
        self.votes_on_comments
            .borrow_mut()
            .push((number, member_id));
        self
    }

    /// Keeps an **Image** keyed `key` on the **Problem** numbered `number`.
    pub fn with_image(self, number: i64, key: ImageKey) -> Self {
        self.images.borrow_mut().push((number, key));
        self
    }

    /// Every **Image** kept, as the number of its **Problem** and its key.
    pub fn images(&self) -> Vec<(i64, ImageKey)> {
        self.images.borrow().clone()
    }

    /// Keeps a **Report** about the **Problem** numbered `number`.
    pub fn with_report(self, number: i64) -> Self {
        self.reports.borrow_mut().push(number);
        self
    }

    /// The number of the **Problem** each **Report** is about, in the order it was sent.
    pub fn reports(&self) -> Vec<i64> {
        self.reports.borrow().clone()
    }

    /// The record of every **Removed** **Problem**, in the order it was removed.
    pub fn records(&self) -> Vec<RemovalRecord> {
        self.records.borrow().clone()
    }

    /// When the **Problem** numbered `number` was last edited, or `None` when it never was.
    pub fn edited_at(&self, number: i64) -> Option<OffsetDateTime> {
        self.edited.borrow().get(&number).copied()
    }

    /// Every **Problem** posted, in the order it was stored.
    pub fn posts(&self) -> Vec<Post> {
        self.posts.borrow().clone()
    }

    /// Every **Vote**, as the number of the **Problem** and the **Member** who holds it, in the
    /// order it was cast.
    pub fn votes(&self) -> Vec<(i64, MemberId)> {
        self.votes.borrow().clone()
    }

    /// Each **Vote** kept on a **Solution**, as its number and who holds it.
    pub fn votes_on_solutions(&self) -> Vec<(i64, MemberId)> {
        self.votes_on_solutions.borrow().clone()
    }

    /// Each **Vote** kept on a **Comment**, as its number and who holds it.
    pub fn votes_on_comments(&self) -> Vec<(i64, MemberId)> {
        self.votes_on_comments.borrow().clone()
    }

    /// Keeps a row for the **Tag** folded as `folded`, whether or not a **Problem** carries it.
    pub fn with_tag(self, folded: &str) -> Self {
        self.tag_rows.folded.borrow_mut().insert(folded.to_owned());
        self
    }

    /// Logs a **Tag** created by `member_id` at `created_at`.
    pub fn with_tag_created(self, member_id: MemberId, created_at: OffsetDateTime) -> Self {
        self.tag_rows
            .creations
            .borrow_mut()
            .push((member_id, created_at));
        self
    }

    /// The folded form of each **Tag** that has a row, in order.
    pub fn tags(&self) -> Vec<String> {
        self.tag_rows.folded.borrow().iter().cloned().collect()
    }

    /// The log of **Tags** created, in the order they were logged.
    pub fn tag_creations(&self) -> Vec<(MemberId, OffsetDateTime)> {
        self.tag_rows.creations.borrow().clone()
    }

    /// Records the folded form `folded` as refused, as `tag refuse` does.
    pub fn with_refused_tag(self, folded: &str) -> Self {
        self.refused_tags.borrow_mut().insert(folded.to_owned());
        self
    }

    /// Records that the folded form `folded` stands for the **Tag** displayed as `display`, as
    /// `tag merge` does, without giving that Tag a row: as a merge of a word no **Problem**
    /// carries leaves it, or the edit or removal of the target's last Problem. Chain
    /// [`InMemoryProblems::with_tag`] for a target with a row.
    pub fn with_merged_tag(self, folded: &str, display: &str) -> Self {
        self.merged_tags
            .borrow_mut()
            .insert(folded.to_owned(), display.to_owned());
        self
    }

    /// The folded forms refused, in order.
    pub fn refused_tags(&self) -> Vec<String> {
        self.refused_tags.borrow().iter().cloned().collect()
    }

    /// Each folded form a merge recorded, beside the display form of the **Tag** it stands
    /// for, in order of folded form.
    pub fn merged_tags(&self) -> Vec<(String, String)> {
        self.merged_tags
            .borrow()
            .iter()
            .map(|(folded, display)| (folded.clone(), display.clone()))
            .collect()
    }

    /// Deletes the row of each **Tag** of `candidates`, every one when `None`, that no
    /// **Problem** carries, and answers how many: an edit and a removal pass the Tags they took
    /// off, as the adapter deletes only those, and the cleanup passes `None`.
    fn drop_unused_tags(&self, candidates: Option<&[String]>) -> u64 {
        let carried: BTreeSet<String> = self
            .posts
            .borrow()
            .iter()
            .flat_map(|post| folded(&post.tags))
            .collect();
        let mut tags = self.tag_rows.folded.borrow_mut();
        let before = tags.len();
        tags.retain(|tag| {
            carried.contains(tag) || candidates.is_some_and(|taken_off| !taken_off.contains(tag))
        });
        u64::try_from(before - tags.len()).unwrap()
    }

    /// The number the next **Problem** posted takes: past every stored one, every **Removed**
    /// one, and every one kept taken, as a sequence never hands a number out twice (ADR 0018).
    pub fn next_number(&self) -> i64 {
        let last_stored = self.states.borrow().keys().max().copied();
        let last_removed = self
            .records
            .borrow()
            .iter()
            .map(RemovalRecord::number)
            .max();
        let last = last_stored.max(last_removed).unwrap_or(0);
        last.max(self.numbers_taken_through.get()) + 1
    }

    /// The **Problem** numbered `number` a **Member** posted, if it is still stored.
    fn post(&self, number: i64) -> Option<Post> {
        self.posts
            .borrow()
            .iter()
            .find(|post| post.number == number)
            .cloned()
    }

    /// Erases the **Problem** `record` names, its **Votes** and its **Reports**, and keeps the
    /// record. Answers what went with it.
    fn erase(&self, record: RemovalRecord) -> RemovedProblem {
        let number = record.number();
        let taken_off = self.post(number).map(|post| folded(&post.tags));
        self.records.borrow_mut().push(record);
        self.posts.borrow_mut().retain(|post| post.number != number);
        let votes = drop_where(&mut self.votes.borrow_mut(), |(on, _)| *on == number);
        let reports = drop_where(&mut self.reports.borrow_mut(), |about| *about == number);
        let (images, kept) = self
            .images
            .take()
            .into_iter()
            .partition(|(on, _)| *on == number);
        *self.images.borrow_mut() = kept;
        self.drop_unused_tags(Some(&taken_off.unwrap_or_default()));
        RemovedProblem {
            comments: 0,
            votes,
            reports,
            images: images.into_iter().map(|(_, key)| key).collect(),
        }
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every **Problem's** number and state, in order of number.
    pub fn states(&self) -> Vec<(i64, PostState)> {
        self.states
            .borrow()
            .iter()
            .map(|(number, state)| (*number, state.clone()))
            .collect()
    }

    /// When each **Problem** posted after `after` was posted, across the site and by
    /// `member_id`, a **Removed** one included.
    fn counted(&self, member_id: MemberId, after: OffsetDateTime) -> CountedPosts {
        let posted_at = |by: Option<MemberId>| -> Vec<_> {
            let posts = self.posts.borrow();
            let on_the_site = posts
                .iter()
                .filter(|post| by.is_none_or(|by| post.posted_by == by))
                .map(|post| post.problem.created_at());
            let records = self.records.borrow();
            let removed = records
                .iter()
                .filter(|record| by.is_none_or(|by| record.posted_by() == Some(by)))
                .map(RemovalRecord::posted_at);
            on_the_site
                .chain(removed)
                .filter(|at| *at > after)
                .collect()
        };
        CountedPosts {
            across_the_site: posted_at(None),
            by_the_member: posted_at(Some(member_id)),
        }
    }

    /// The **Problem** numbered `number` if anyone can see it, or why a **Vote** on it by
    /// `member_id` changes nothing.
    fn votable(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<VotedProblem, Voting<VotedProblem>> {
        if self.departed.borrow().contains(&member_id) {
            return Err(Voting::NoMember);
        }
        if self.states.borrow().get(&number) != Some(&PostState::Shown) {
            return Err(Voting::NotFound);
        }
        let title = self
            .posts
            .borrow()
            .iter()
            .find(|post| post.number == number)
            .map(|post| post.problem.title().to_owned())
            .unwrap_or_default();
        Ok(VotedProblem { number, title })
    }

    fn check(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }
}

impl ProblemRepository for InMemoryProblems {
    async fn category_slugs(&self) -> Result<Vec<String>, RepositoryError> {
        self.check()?;
        Ok(CATEGORIES.map(str::to_owned).to_vec())
    }

    async fn post(
        &self,
        problem: &Problem,
        categories: &CategoryChoice,
        tags: &Tags,
        posted_by: MemberId,
        caps: &CapsInForce,
        new_tags: &NewTagCap,
    ) -> Result<Posting, RepositoryError> {
        self.check()?;
        if self.departed.borrow().contains(&posted_by) {
            return Ok(Posting::NoMember);
        }
        let earlier = self.posts.borrow().iter().rev().find_map(|post| {
            let same = post.posted_by == posted_by
                && post.problem.title() == problem.title()
                && post.problem.description() == problem.description();
            same.then(|| EarlierProblem {
                number: post.number,
                posted_at: post.problem.created_at(),
            })
        });
        if let Some(earlier) = earlier {
            return Ok(Posting::AlreadyPosted(earlier));
        }
        let counted = self.counted(posted_by, caps.counted_after());
        let fills_site_cap = match caps.judge(counted.stored()) {
            Ok(fills_site_cap) => fills_site_cap,
            Err(reached) => return Ok(Posting::CapReached(reached)),
        };
        let created_at = problem.created_at();
        if let Err(reached) = self.tag_rows.create(tags, posted_by, new_tags, created_at) {
            return Ok(Posting::TagCapReached(reached));
        }
        let number = self.next_number();
        self.states.borrow_mut().insert(number, PostState::Shown);
        self.posts.borrow_mut().push(Post {
            number,
            problem: problem.clone(),
            categories: categories.slugs().to_vec(),
            tags: displays(tags),
            posted_by,
        });
        Ok(Posting::Posted {
            number,
            fills_site_cap,
        })
    }

    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError> {
        self.check()?;
        Ok(self.counted(member_id, after))
    }

    async fn remove(
        &self,
        number: i64,
        remover: Remover,
        removed_at: OffsetDateTime,
    ) -> Result<Removing, RepositoryError> {
        self.check()?;
        let post = self.post(number);
        let posted_by = post.as_ref().map(|post| post.posted_by);
        if let Some(member_id) = remover.poster() {
            if self.departed.borrow().contains(&member_id) {
                return Ok(Removing::NoMember);
            }
            let recorded =
                self.records.borrow().iter().any(|record| {
                    record.number() == number && record.posted_by() == Some(member_id)
                });
            if recorded {
                return Ok(Removing::AlreadyRemoved);
            }
            if posted_by != Some(member_id) {
                return Ok(Removing::NoProblem);
            }
        }
        let Some(state) = self.states.borrow_mut().remove(&number) else {
            return Ok(Removing::NoProblem);
        };
        let hiding = match &state {
            PostState::Shown => None,
            PostState::Hidden(hiding) => Some(hiding),
        };
        // A Problem only `with_problem` stored was posted by nobody, at `NOW`.
        let posted_at = post.map_or(NOW, |post| post.problem.created_at());
        let record = RemovalRecord::new(
            PostKind::Problem,
            number,
            posted_at,
            posted_by,
            hiding,
            remover,
            removed_at,
        );
        Ok(Removing::Removed(self.erase(record)))
    }

    async fn edit(
        &self,
        number: i64,
        edited_by: MemberId,
        revision: Option<Revision<'_>>,
        edited_at: OffsetDateTime,
        new_tags: &NewTagCap,
    ) -> Result<Editing, RepositoryError> {
        self.check()?;
        if self.departed.borrow().contains(&edited_by) {
            return Ok(Editing::NoMember);
        }
        let mut posts = self.posts.borrow_mut();
        let Some(index) = posts
            .iter()
            .position(|post| post.number == number && post.posted_by == edited_by)
        else {
            return Ok(Editing::NoProblem);
        };
        if matches!(
            self.states.borrow().get(&number),
            Some(PostState::Hidden(_))
        ) {
            return Ok(Editing::Hidden);
        }
        let Some(revision) = revision else {
            return Ok(Editing::Refused);
        };
        let text = revision.text;
        let stored = &posts[index];
        let categories = revision.categories.slugs().to_vec();
        let tags = displays(revision.tags);
        let typed_folded = sorted(
            revision
                .tags
                .as_slice()
                .iter()
                .map(|tag| tag.folded().to_owned())
                .collect(),
        );
        if text.is_stored_as(
            stored.problem.title(),
            stored.problem.description(),
            stored.problem.place(),
        ) && sorted(categories.clone()) == sorted(stored.categories.clone())
            && typed_folded == folded(&stored.tags)
        {
            return Ok(Editing::Unchanged);
        }
        let duplicate = posts.iter().rev().find(|post| {
            post.number != number
                && post.posted_by == edited_by
                && post.problem.title() == text.title()
                && post.problem.description() == text.description()
        });
        if let Some(duplicate) = duplicate {
            return Ok(Editing::Duplicate(duplicate.number));
        }
        if let Err(reached) = self
            .tag_rows
            .create(revision.tags, edited_by, new_tags, edited_at)
        {
            return Ok(Editing::TagCapReached(reached));
        }
        let stored = &posts[index].problem;
        let edited = Problem::from_storage(
            stored.id(),
            text.title().to_owned(),
            text.description().to_owned(),
            text.place().map(str::to_owned),
            stored.created_at(),
            edited_at,
        );
        let post = &mut posts[index];
        let taken_off = folded(&post.tags);
        post.problem = edited;
        post.categories = categories;
        post.tags = tags;
        self.edited.borrow_mut().insert(number, edited_at);
        drop(posts);
        self.drop_unused_tags(Some(&taken_off));
        Ok(Editing::Edited)
    }

    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError> {
        self.check()?;
        let number = removal.number;
        let recorded = self
            .records
            .borrow()
            .iter()
            .any(|record| record.number() == number);
        if recorded {
            return Ok(false);
        }
        let Some(state) = self.states.borrow_mut().remove(&number) else {
            return Ok(false);
        };
        let hiding = match &state {
            PostState::Shown => None,
            PostState::Hidden(hiding) => Some(hiding),
        };
        let post = self.post(number);
        let posted_by = post.as_ref().map(|post| post.posted_by);
        let posted_at = post.map_or(NOW, |post| post.problem.created_at());
        self.erase(RemovalRecord::again(
            PostKind::Problem,
            posted_at,
            posted_by,
            hiding,
            removal,
        ));
        Ok(true)
    }

    async fn keep_numbers_taken_through(&self, number: i64) -> Result<(), RepositoryError> {
        self.check()?;
        let taken = self.numbers_taken_through.get().max(number);
        self.numbers_taken_through.set(taken);
        Ok(())
    }
}

impl TagRepository for InMemoryProblems {
    async fn rulings(&self, typed: &[Tag]) -> Result<TagRulings, RepositoryError> {
        self.check()?;
        let merged: Vec<(String, Tag)> = typed
            .iter()
            .filter_map(|tag| {
                let display = self.merged_tags.borrow().get(tag.folded()).cloned()?;
                Some((tag.folded().to_owned(), Tag::new(&display).unwrap()))
            })
            .collect();
        let named: BTreeSet<&str> = typed
            .iter()
            .chain(merged.iter().map(|(_, target)| target))
            .map(Tag::folded)
            .collect();
        let refused: Vec<String> = self
            .refused_tags
            .borrow()
            .iter()
            .filter(|folded| named.contains(folded.as_str()))
            .cloned()
            .collect();
        Ok(TagRulings::new(refused, merged))
    }

    async fn refuse(&self, tag: &Tag) -> Result<TaggedPosts, RepositoryError> {
        self.check()?;
        let mut touched = 0;
        for post in self.posts.borrow_mut().iter_mut() {
            let before = post.tags.len();
            post.tags.retain(|display| !displays_as(display, tag));
            touched += u64::from(post.tags.len() != before);
        }
        self.tag_rows.folded.borrow_mut().remove(tag.folded());
        self.refused_tags
            .borrow_mut()
            .insert(tag.folded().to_owned());
        Ok(problems_alone(touched))
    }

    async fn allow(&self, tag: &Tag) -> Result<bool, RepositoryError> {
        self.check()?;
        Ok(self.refused_tags.borrow_mut().remove(tag.folded()))
    }

    async fn merge(&self, from: &Tag, into: &Tag) -> Result<TaggedPosts, RepositoryError> {
        self.check()?;
        let mut touched = 0;
        for post in self.posts.borrow_mut().iter_mut() {
            if let Some(first) = post
                .tags
                .iter()
                .position(|display| displays_as(display, from))
            {
                touched += 1;
                post.tags[first] = into.display().to_owned();
                let mut seen = false;
                post.tags.retain(|display| {
                    let repeat = seen && displays_as(display, into);
                    seen |= displays_as(display, into);
                    !repeat
                });
            }
            for display in post
                .tags
                .iter_mut()
                .filter(|display| displays_as(display, into))
            {
                into.display().clone_into(display);
            }
        }
        let mut tags = self.tag_rows.folded.borrow_mut();
        if touched > 0 {
            tags.insert(into.folded().to_owned());
        }
        let mut merged = self.merged_tags.borrow_mut();
        merged.remove(into.folded());
        for target in merged.values_mut() {
            if displays_as(target, from) || displays_as(target, into) {
                into.display().clone_into(target);
            }
        }
        if from != into {
            tags.remove(from.folded());
            merged.insert(from.folded().to_owned(), into.display().to_owned());
        }
        Ok(problems_alone(touched))
    }

    async fn forget_creations_before(&self, before: OffsetDateTime) -> Result<(), RepositoryError> {
        self.check()?;
        drop_where(&mut self.tag_rows.creations.borrow_mut(), |(_, at)| {
            *at <= before
        });
        Ok(())
    }

    async fn delete_unused(&self) -> Result<u64, RepositoryError> {
        self.check()?;
        Ok(self.drop_unused_tags(None))
    }
}

/// `problems` **Problems** and no **Solution**: what a command on a **Tag** acted on here, since
/// this fake holds Problems alone.
pub const fn problems_alone(problems: u64) -> TaggedPosts {
    TaggedPosts {
        problems,
        solutions: 0,
    }
}

/// Whether `display` is a display form of `tag`, in any spelling.
fn displays_as(display: &str, tag: &Tag) -> bool {
    fold_all(display) == tag.folded()
}

/// The display forms of `tags`, in the order they were handed over.
fn displays(tags: &Tags) -> Vec<String> {
    tags.as_slice()
        .iter()
        .map(|tag| tag.display().to_owned())
        .collect()
}

/// The folded forms of the **Tags** whose display forms are `displays`, sorted: what tells two
/// sets of Tags apart.
fn folded(displays: &[String]) -> Vec<String> {
    sorted(displays.iter().map(|display| fold_all(display)).collect())
}

fn sorted(mut items: Vec<String>) -> Vec<String> {
    items.sort_unstable();
    items
}

/// Drops every item of `kept` that is `gone`, and answers how many it dropped.
fn drop_where<T>(kept: &mut Vec<T>, gone: impl Fn(&T) -> bool) -> u64 {
    let before = kept.len();
    kept.retain(|item| !gone(item));
    u64::try_from(before - kept.len()).unwrap()
}

impl VoteRepository for InMemoryProblems {
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        _cast_at: OffsetDateTime,
    ) -> Result<Voting<VotedProblem>, RepositoryError> {
        self.check()?;
        let problem = match self.votable(number, member_id) {
            Ok(problem) => problem,
            Err(unchanged) => return Ok(unchanged),
        };
        let vote = (number, member_id);
        if !self.votes.borrow().contains(&vote) {
            self.votes.borrow_mut().push(vote);
        }
        Ok(Voting::Done(problem))
    }

    async fn withdraw(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Voting<VotedProblem>, RepositoryError> {
        self.check()?;
        let problem = match self.votable(number, member_id) {
            Ok(problem) => problem,
            Err(unchanged) => return Ok(unchanged),
        };
        self.votes
            .borrow_mut()
            .retain(|vote| *vote != (number, member_id));
        Ok(Voting::Done(problem))
    }

    async fn remove_every_vote_of(
        &self,
        member_id: MemberId,
    ) -> Result<RemovedVotes, RepositoryError> {
        self.check()?;
        Ok(RemovedVotes {
            on_problems: drop_where(&mut self.votes.borrow_mut(), |(_, voter)| {
                *voter == member_id
            }),
            on_solutions: drop_where(&mut self.votes_on_solutions.borrow_mut(), |(_, voter)| {
                *voter == member_id
            }),
            on_comments: drop_where(&mut self.votes_on_comments.borrow_mut(), |(_, voter)| {
                *voter == member_id
            }),
        })
    }
}

/// The version of the **Privacy notice** the fake Members consented to.
pub const IN_FORCE: u32 = 1;
pub const TITLE: &str = "No pharmacy opens at night in Guamani";

pub fn ana() -> Member {
    member(1, "ana")
}

pub fn beto() -> Member {
    member(2, "beto")
}

pub fn site() -> InMemoryMembers {
    InMemoryMembers::default()
        .with_login(&address("ana"), &ana())
        .with_login(&address("beto"), &beto())
}

pub fn blocked_ana() -> InMemoryMembers {
    let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
    site().with_block(&address("ana"), block)
}

/// One **Problem**, numbered 1 and titled [`TITLE`], posted by Beto.
pub fn betos_problem() -> InMemoryProblems {
    let problems = InMemoryProblems::default();
    let beto = beto();
    let posting = PostingRequest {
        member: &beto,
        consent_version: IN_FORCE,
        id: Uuid::from_u128(1),
        title: TITLE,
        description: "The nearest one is an hour away.",
        place: None,
        categories: &["salud"],
        tags: "",
    };
    let operator = InMemoryOperator::default();
    block_on(post_problem(
        &site(),
        &problems,
        &problems,
        &operator,
        posting,
        NOW,
    ))
    .unwrap();
    problems
}

/// Ana posts a **Problem** `seed` days after [`NOW`], so no posting cap refuses it, under the id
/// `seed`, titled by it so no two are alike, carrying `tags` as typed, and answers what became
/// of it.
pub fn ana_posts_tagged(
    problems: &InMemoryProblems,
    seed: u128,
    tags: &str,
) -> Result<ProblemPosted, PostProblemError> {
    let ana = ana();
    let title = format!("No bus after ten on line {seed}");
    let posting = PostingRequest {
        member: &ana,
        consent_version: IN_FORCE,
        id: Uuid::from_u128(seed),
        title: &title,
        description: "What happens.",
        place: None,
        categories: &["movilidad"],
        tags,
    };
    let operator = InMemoryOperator::default();
    let days = i64::try_from(seed).unwrap();
    block_on(post_problem(
        &site(),
        problems,
        problems,
        &operator,
        posting,
        NOW + time::Duration::days(days),
    ))
}

/// The display forms of the **Tags** each stored **Problem** carries, by number.
pub fn tags_by_number(problems: &InMemoryProblems) -> Vec<(i64, Vec<String>)> {
    problems
        .posts()
        .into_iter()
        .map(|post| (post.number, post.tags))
        .collect()
}

/// Makes the **Problem** numbered 1 **Hidden**, as spam.
pub fn hide_the_first(problems: &InMemoryProblems) {
    let hiding = Hiding::new(ReportReason::SpamOrAdvertising, "", NOW);
    let mut states = problems.states.borrow_mut();
    *states.get_mut(&1).unwrap() = PostState::Hidden(hiding);
}

pub fn request(member: &Member, number: i64) -> VoteRequest<'_> {
    VoteRequest {
        member,
        consent_version: IN_FORCE,
        number,
    }
}

pub fn the_first() -> VotedProblem {
    VotedProblem {
        number: 1,
        title: TITLE.to_owned(),
    }
}
