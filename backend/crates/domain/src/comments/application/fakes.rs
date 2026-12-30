//! A handwritten in-memory fake of the ports, for the use cases' unit tests.

#![allow(clippy::unwrap_used)]

use std::cell::{Cell, RefCell};

use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{
    CommentEditing, CommentRemoving, CommentRepository, CommentShownAgain, CommentVoteRepository,
    EarlierComment, NewComment, NotWritten, RemovedComment, ReplyPlace, SentTo, WriteStored,
    WrittenComment,
};
use crate::comments::{
    AnsweredComment, CommentRemovalRecord, CommentState, CommentText, CommentToRecord,
    CommentWithReplies, CommentWithStates, NotHideable, NotShowable, Reach, ReplyState,
    StoredComment,
};
use crate::members::application::RepositoryError;
use crate::members::application::fakes::NOW;
use crate::members::{Member, MemberId};
use crate::problems::application::{CountedPosts, Voting};
use crate::problems::{CapsInForce, Hiding, ListedRemoval, PostNumber, Remover};
use crate::reports::ReportReason;

/// A row of the fake: a **Comment**, a **Reply** or a placeholder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptComment {
    pub number: i64,
    pub post: PostNumber,
    /// The number of the one it hangs under, when it is a **Reply**.
    pub hangs_under: Option<i64>,
    /// What was written, and by whom; `None` for one a test only stands there.
    pub written: Option<(NewComment, MemberId)>,
    pub edited_at: Option<OffsetDateTime>,
    pub state: CommentState,
    /// What was recorded when it was **Hidden**, if it is.
    pub hide: Option<KeptHide>,
}

/// The hide of a row of the fake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptHide {
    pub hiding: Hiding,
    /// Whether a **Reply** was **Hidden** together with the **Comment** above it.
    pub with_comment: bool,
}

/// What a **Comment** a test stands **Hidden** was **Hidden** for.
pub fn stood_hiding() -> Hiding {
    Hiding::new(ReportReason::Other, "", NOW)
}

impl KeptComment {
    fn become_hidden(&mut self, hiding: &Hiding, with_comment: bool) {
        self.state = CommentState::Hidden;
        self.hide = Some(KeptHide {
            hiding: hiding.clone(),
            with_comment,
        });
    }
}

/// The **Posts** of both kinds and the **Comments** under them, kept in memory.
#[derive(Default)]
pub struct InMemoryComments {
    /// Each **Post**, and whether it is **Hidden**.
    posts: Vec<(PostNumber, bool)>,
    comments: RefCell<Vec<KeptComment>>,
    /// The number of the **Comment** each **Vote** is on, and who holds it.
    votes: RefCell<Vec<(i64, MemberId)>>,
    /// The records of **Removed** ones.
    records: RefCell<Vec<CommentRemovalRecord>>,
    /// The highest number kept taken, whether or not a row ever had it.
    taken_through: Cell<i64>,
    departed: Option<MemberId>,
    failing: Cell<bool>,
}

impl InMemoryComments {
    pub fn with_post(mut self, post: PostNumber) -> Self {
        self.posts.push((post, false));
        self
    }

    pub fn with_hidden_post(mut self, post: PostNumber) -> Self {
        self.posts.push((post, true));
        self
    }

    /// Stands a **Comment** in `state` under `post`, under the one numbered `hangs_under` when
    /// given, with the next number.
    pub fn with_comment(
        self,
        post: PostNumber,
        hangs_under: Option<i64>,
        state: CommentState,
    ) -> Self {
        self.keep(post, hangs_under, state, None);
        self
    }

    /// Stands a **Comment** `poster` wrote at [`NOW`], as [`Self::with_comment`] stands one.
    pub fn with_comment_by(
        self,
        poster: &Member,
        post: PostNumber,
        hangs_under: Option<i64>,
        state: CommentState,
    ) -> Self {
        let comment = NewComment {
            id: Uuid::nil(),
            text: CommentText::new("Hola").unwrap(),
            written_at: NOW,
        };
        self.keep(post, hangs_under, state, Some((comment, poster.id())));
        self
    }

    /// Stands the record of a **Removed** **Comment**.
    pub fn with_record(self, record: CommentRemovalRecord) -> Self {
        self.records.borrow_mut().push(record);
        self
    }

    /// Stands a **Vote** of `voter` on the row numbered `number`, whatever its state.
    pub fn with_vote(self, number: i64, voter: &Member) -> Self {
        self.votes.borrow_mut().push((number, voter.id()));
        self
    }

    /// Has the **Member** `member_id` leave the site before anything is written.
    pub const fn without_member(mut self, member_id: MemberId) -> Self {
        self.departed = Some(member_id);
        self
    }

    /// **Hides** the **Comment** numbered `number`.
    pub fn hide(&self, number: i64) {
        for kept in self.comments.borrow_mut().iter_mut() {
            if kept.number == number {
                kept.become_hidden(&stood_hiding(), false);
            }
        }
    }

    /// The one numbered `number` or the one above it, with its **Replies**, as a hide is judged.
    fn states(&self, number: i64) -> Option<CommentWithStates> {
        let kept = self.numbered(number)?;
        let comment = self.numbered(kept.hangs_under.unwrap_or(number))?;
        let stored = |kept: &KeptComment| StoredComment {
            number: kept.number,
            state: kept.state,
        };
        let comments = self.comments.borrow();
        let replies = comments
            .iter()
            .filter(|reply| reply.hangs_under == Some(comment.number));
        Some(CommentWithStates {
            comment: stored(&comment),
            replies: replies
                .map(|reply| ReplyState {
                    reply: stored(reply),
                    hidden_with_comment: reply.hide.as_ref().is_some_and(|hide| hide.with_comment),
                })
                .collect(),
        })
    }

    /// Makes every call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    pub fn comments(&self) -> Vec<KeptComment> {
        self.comments.borrow().clone()
    }

    pub fn votes(&self) -> Vec<(i64, MemberId)> {
        self.votes.borrow().clone()
    }

    pub fn records(&self) -> Vec<CommentRemovalRecord> {
        self.records.borrow().clone()
    }

    /// The number the next **Comment** written takes.
    pub fn next_number(&self) -> i64 {
        let last = self.comments.borrow().last().map_or(0, |last| last.number);
        last.max(self.taken_through.get()) + 1
    }

    /// Whether a record still names `member_id` as who posted the **Comment** numbered `number`.
    fn removed_by(&self, number: i64, member_id: MemberId) -> bool {
        let records = self.records.borrow();
        records
            .iter()
            .any(|record| record.number() == number && record.posted_by() == Some(member_id))
    }

    /// The **Comment** numbered `number` or the one above it, with its **Replies**.
    fn with_its_replies(&self, kept: &KeptComment) -> Option<CommentWithReplies> {
        let above = self.numbered(kept.hangs_under.unwrap_or(kept.number))?;
        let comments = self.comments.borrow();
        let replies = comments
            .iter()
            .filter(|reply| reply.hangs_under == Some(above.number));
        Some(CommentWithReplies {
            number: above.number,
            placeholder: above.state == CommentState::Placeholder,
            replies: replies.map(|reply| reply.number).collect(),
        })
    }

    /// Removes the row `kept` as far as `reach` says, for `reason` when a maintainer does.
    fn erase(
        &self,
        kept: &KeptComment,
        reach: Reach,
        reason: Option<ReportReason>,
        removed_at: OffsetDateTime,
    ) -> Option<RemovedComment> {
        let rows = self.with_its_replies(kept)?;
        let removed = rows.reached_from(kept.number, reach);
        for number in &removed {
            self.record(*number, reason, removed_at);
        }
        let left = rows.after_removing(&removed);
        let mut votes = self.votes.borrow_mut();
        votes.retain(|(number, _)| !left.votes_gone.contains(number));
        let mut comments = self.comments.borrow_mut();
        comments.retain(|kept| !left.gone.contains(&kept.number));
        for kept in comments.iter_mut() {
            if left.placeholder == Some(kept.number) {
                kept.written = None;
                kept.edited_at = None;
                kept.hide = None;
                kept.state = CommentState::Placeholder;
            }
        }
        Some(RemovedComment {
            replies: removed.len() as u64 - 1,
            reports: 0,
            leaves_placeholder: left.placeholder.is_some(),
        })
    }

    /// Records `number` as **Removed** at `removed_at`, for `reason` when a maintainer did it.
    fn record(&self, number: i64, reason: Option<ReportReason>, removed_at: OffsetDateTime) {
        let Some(kept) = self.numbered(number) else {
            return;
        };
        let written = kept.written.as_ref();
        let comment = CommentToRecord {
            number,
            post: kept.post,
            written_at: written.map_or(NOW, |(comment, _)| comment.written_at),
            posted_by: written.map(|(_, posted_by)| *posted_by),
            hiding: kept.hide.map(|hide| hide.hiding),
        };
        let record = CommentRemovalRecord::new(&comment, reason, removed_at);
        self.records.borrow_mut().push(record);
    }

    fn keep(
        &self,
        post: PostNumber,
        hangs_under: Option<i64>,
        state: CommentState,
        written: Option<(NewComment, MemberId)>,
    ) -> i64 {
        let number = self.next_number();
        let mut comments = self.comments.borrow_mut();
        comments.push(KeptComment {
            number,
            post,
            hangs_under,
            written,
            edited_at: None,
            state,
            hide: (state == CommentState::Hidden).then(|| KeptHide {
                hiding: stood_hiding(),
                with_comment: false,
            }),
        });
        number
    }

    fn numbered(&self, number: i64) -> Option<KeptComment> {
        let comments = self.comments.borrow();
        comments.iter().find(|kept| kept.number == number).cloned()
    }

    fn judge_post(&self, post: PostNumber) -> Result<(), NotWritten> {
        match self.posts.iter().find(|(kept, _)| *kept == post) {
            None => Err(NotWritten::NoPost),
            Some((_, true)) => Err(NotWritten::HiddenPost),
            Some((_, false)) => Ok(()),
        }
    }

    /// Why a **Vote** by `member_id` on the **Comment** numbered `number` changes nothing, or
    /// [`Voting::Done`] when anyone can read that one.
    fn judge_vote(&self, number: i64, member_id: MemberId) -> Voting<()> {
        if self.departed == Some(member_id) {
            return Voting::NoMember;
        }
        let in_view = self.numbered(number).is_some_and(|kept| {
            kept.state == CommentState::Shown && self.judge_post(kept.post).is_ok()
        });
        if in_view {
            Voting::Done(())
        } else {
            Voting::NotFound
        }
    }

    /// The **Post** of a **Reply** sent to `number` and the **Comment** it answers, if both are open.
    fn judge_answered(&self, number: i64) -> Result<(PostNumber, AnsweredComment), NotWritten> {
        let kept = self.numbered(number).ok_or(NotWritten::NoComment)?;
        self.judge_post(kept.post)?;
        let stored = |kept: &KeptComment| StoredComment {
            number: kept.number,
            state: kept.state,
        };
        let above = kept.hangs_under.and_then(|above| self.numbered(above));
        let answered = AnsweredComment {
            comment: stored(&kept),
            above: above.as_ref().map(stored),
        };
        answered.judge_open()?;
        Ok((kept.post, answered))
    }

    /// How many **Replies** hang under the **Comment** numbered `number`, **Hidden** ones counted.
    fn replies_under(&self, number: i64) -> usize {
        let comments = self.comments.borrow();
        let replies = comments
            .iter()
            .filter(|kept| kept.hangs_under == Some(number));
        replies.count()
    }

    /// The latest **Comment** `posted_by` wrote with the text of `comment` at the place `reply`
    /// says under `post`.
    fn earlier(
        &self,
        comment: &NewComment,
        post: PostNumber,
        reply: Option<ReplyPlace>,
        posted_by: MemberId,
    ) -> Option<EarlierComment> {
        let hangs_under = reply.map(|place| place.hangs_under);
        self.comments.borrow().iter().rev().find_map(|kept| {
            let (written, by) = kept.written.as_ref()?;
            let same = *by == posted_by
                && written.text == comment.text
                && (kept.post, kept.hangs_under) == (post, hangs_under);
            same.then_some(EarlierComment {
                comment: WrittenComment {
                    number: kept.number,
                    post,
                    reply,
                },
                written_at: written.written_at,
            })
        })
    }

    /// When each **Comment** written after `after` was written, across the site and by
    /// `member_id`, a **Removed** one included.
    fn counted(&self, member_id: MemberId, after: OffsetDateTime) -> CountedPosts {
        let comments = self.comments.borrow();
        let written = comments.iter().filter_map(|kept| {
            let (comment, posted_by) = kept.written.as_ref()?;
            Some((*posted_by, comment.written_at))
        });
        let written = written.map(|(by, at)| (Some(by), at));
        let records = self.records.borrow();
        let records = records
            .iter()
            .map(|record| (record.posted_by(), record.written_at()));
        let counted: Vec<_> = written
            .chain(records)
            .filter(|(_, at)| *at > after)
            .collect();
        CountedPosts {
            across_the_site: counted.iter().map(|(_, at)| *at).collect(),
            by_the_member: counted
                .iter()
                .filter(|(by, _)| *by == Some(member_id))
                .map(|(_, at)| *at)
                .collect(),
        }
    }
}

impl CommentRepository for InMemoryComments {
    async fn write(
        &self,
        comment: &NewComment,
        sent_to: SentTo,
        posted_by: MemberId,
        caps: &CapsInForce,
    ) -> Result<Result<WriteStored, NotWritten>, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        if self.departed == Some(posted_by) {
            return Ok(Err(NotWritten::NoMember));
        }
        let judged = match sent_to {
            SentTo::Post(post) => self.judge_post(post).map(|()| (post, None)),
            SentTo::Comment(number) => self
                .judge_answered(number)
                .map(|(post, answered)| (post, Some(answered))),
        };
        let (post, answered) = match judged {
            Ok(open) => open,
            Err(refused) => return Ok(Err(refused)),
        };
        let reply = answered.map(|answered| ReplyPlace {
            hangs_under: answered.hangs_under(),
            sent_to: answered.comment.number,
        });
        if let Some(earlier) = self.earlier(comment, post, reply, posted_by) {
            return Ok(Err(NotWritten::AlreadyWritten(earlier)));
        }
        if let Some(answered) = answered {
            let replies = self.replies_under(answered.hangs_under());
            if let Err(refused) = answered.judge(replies) {
                return Ok(Err(refused.into()));
            }
        }
        let counted = self.counted(posted_by, caps.counted_after());
        let fills_site_cap = match caps.judge(counted.stored()) {
            Ok(fills_site_cap) => fills_site_cap,
            Err(reached) => return Ok(Err(NotWritten::CapReached(reached))),
        };
        let number = self.keep(
            post,
            reply.map(|place| place.hangs_under),
            CommentState::Shown,
            Some((comment.clone(), posted_by)),
        );
        Ok(Ok(WriteStored {
            comment: WrittenComment {
                number,
                post,
                reply,
            },
            fills_site_cap,
        }))
    }

    async fn edit(
        &self,
        number: i64,
        edited_by: MemberId,
        text: Option<&CommentText>,
        edited_at: OffsetDateTime,
    ) -> Result<CommentEditing, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        if self.departed == Some(edited_by) {
            return Ok(CommentEditing::NoMember);
        }
        let mut comments = self.comments.borrow_mut();
        let Some(kept) = comments.iter_mut().find(|kept| kept.number == number) else {
            return Ok(CommentEditing::NoComment);
        };
        let Some((written, _)) = kept.written.as_mut().filter(|(_, by)| *by == edited_by) else {
            return Ok(CommentEditing::NoComment);
        };
        if self.judge_post(kept.post).is_err() {
            return Ok(CommentEditing::HiddenPost);
        }
        if kept.state == CommentState::Hidden {
            return Ok(CommentEditing::Hidden);
        }
        let Some(text) = text else {
            return Ok(CommentEditing::Refused);
        };
        if written.text == *text {
            return Ok(CommentEditing::Unchanged);
        }
        written.text = text.clone();
        kept.edited_at = Some(edited_at);
        Ok(CommentEditing::Edited)
    }

    async fn remove(
        &self,
        number: i64,
        remover: Remover,
        reach: Reach,
        removed_at: OffsetDateTime,
    ) -> Result<CommentRemoving, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        if let Some(member_id) = remover.poster() {
            if self.departed == Some(member_id) {
                return Ok(CommentRemoving::NoMember);
            }
            if self.removed_by(number, member_id) {
                return Ok(CommentRemoving::AlreadyRemoved);
            }
        }
        let Some(kept) = self.numbered(number) else {
            return Ok(CommentRemoving::NoComment);
        };
        let posted_by = kept.written.as_ref().map(|(_, posted_by)| *posted_by);
        let theirs = remover.poster().is_none() || remover.poster() == posted_by;
        if kept.state == CommentState::Placeholder || !theirs {
            return Ok(CommentRemoving::NoComment);
        }
        let removed = self.erase(&kept, reach, remover.reason(), removed_at);
        Ok(removed.map_or(CommentRemoving::NoComment, CommentRemoving::Removed))
    }

    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        let ListedRemoval {
            number,
            removed_at,
            reason,
        } = *removal;
        let mut records = self.records().into_iter();
        if records.any(|record| record.number() == number) {
            return Ok(false);
        }
        let kept = self.numbered(number);
        let erased = kept.and_then(|kept| self.erase(&kept, Reach::Alone, reason, removed_at));
        Ok(erased.is_some())
    }

    async fn keep_numbers_taken_through(&self, number: i64) -> Result<(), RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        self.taken_through.set(self.taken_through.get().max(number));
        Ok(())
    }

    async fn forget_posters_before(
        &self,
        written_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        let mut records = self.records.borrow_mut();
        for record in records.iter_mut() {
            if record.written_at() < written_before {
                record.forget_poster();
            }
        }
        Ok(())
    }

    async fn hide(
        &self,
        number: i64,
        reach: Reach,
        hiding: &Hiding,
    ) -> Result<Result<u64, NotHideable>, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        let Some(rows) = self.states(number) else {
            return Ok(Err(NotHideable::NoComment));
        };
        let replies = match rows.replies_to_hide(number, reach) {
            Ok(replies) => replies,
            Err(refused) => return Ok(Err(refused)),
        };
        for kept in self.comments.borrow_mut().iter_mut() {
            let with_comment = replies.contains(&kept.number);
            if with_comment || kept.number == number {
                kept.become_hidden(hiding, with_comment);
            }
        }
        Ok(Ok(replies.len() as u64))
    }

    async fn unhide(
        &self,
        number: i64,
        reach: Reach,
    ) -> Result<Result<CommentShownAgain, NotShowable>, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        let Some(rows) = self.states(number) else {
            return Ok(Err(NotShowable::NoComment));
        };
        let replies = match rows.replies_to_show(number, reach) {
            Ok(replies) => replies,
            Err(refused) => return Ok(Err(refused)),
        };
        let hide = self.numbered(number).and_then(|kept| kept.hide).unwrap();
        for kept in self.comments.borrow_mut().iter_mut() {
            if kept.number == number || replies.contains(&kept.number) {
                kept.state = CommentState::Shown;
                kept.hide = None;
            } else if kept.hangs_under == Some(number)
                && let Some(hide) = &mut kept.hide
            {
                hide.with_comment = false;
            }
        }
        Ok(Ok(CommentShownAgain {
            hiding: hide.hiding,
            replies: replies.len() as u64,
        }))
    }

    async fn counted_comments(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        Ok(self.counted(member_id, after))
    }
}

impl CommentVoteRepository for InMemoryComments {
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        _cast_at: OffsetDateTime,
    ) -> Result<Voting<()>, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        let voting = self.judge_vote(number, member_id);
        let vote = (number, member_id);
        if voting == Voting::Done(()) && !self.votes.borrow().contains(&vote) {
            self.votes.borrow_mut().push(vote);
        }
        Ok(voting)
    }

    async fn withdraw(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Voting<()>, RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        let voting = self.judge_vote(number, member_id);
        if voting == Voting::Done(()) {
            let vote = (number, member_id);
            self.votes.borrow_mut().retain(|kept| *kept != vote);
        }
        Ok(voting)
    }

    async fn delete_on_placeholders(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            return Err(RepositoryError);
        }
        self.votes.borrow_mut().retain(|(number, _)| {
            let kept = self.numbered(*number);
            kept.is_none_or(|kept| kept.state != CommentState::Placeholder)
        });
        Ok(())
    }
}
