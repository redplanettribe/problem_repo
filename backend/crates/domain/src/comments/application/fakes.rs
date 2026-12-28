//! A handwritten in-memory fake of the port, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use time::OffsetDateTime;

use super::ports::{
    CommentRepository, EarlierComment, NewComment, NotWritten, ReplyPlace, SentTo, WriteStored,
    WrittenComment,
};
use crate::comments::{AnsweredComment, CommentState, StoredComment};
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::application::CountedPosts;
use crate::problems::{CapsInForce, PostNumber};

/// A row of the fake: a **Comment**, a **Reply** or a placeholder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptComment {
    pub number: i64,
    pub post: PostNumber,
    /// The number of the one it hangs under, when it is a **Reply**.
    pub hangs_under: Option<i64>,
    /// What was written, and by whom; `None` for one a test only stands there.
    pub written: Option<(NewComment, MemberId)>,
    pub state: CommentState,
}

/// The **Posts** of both kinds and the **Comments** under them, kept in memory.
#[derive(Default)]
pub struct InMemoryComments {
    /// Each **Post**, and whether it is **Hidden**.
    posts: Vec<(PostNumber, bool)>,
    comments: RefCell<Vec<KeptComment>>,
    /// The records of **Removed** ones: who wrote each, and when.
    records: RefCell<Vec<(MemberId, OffsetDateTime)>>,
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

    /// Has the **Member** `member_id` leave the site before anything is written.
    pub const fn without_member(mut self, member_id: MemberId) -> Self {
        self.departed = Some(member_id);
        self
    }

    /// **Hides** the **Comment** numbered `number`.
    pub fn hide(&self, number: i64) {
        for kept in self.comments.borrow_mut().iter_mut() {
            if kept.number == number {
                kept.state = CommentState::Hidden;
            }
        }
    }

    /// **Removes** the **Comment** numbered `number`, which was written and has no **Replies**: its
    /// record is left and its row is not.
    pub fn remove(&self, number: i64) {
        self.comments.borrow_mut().retain(|kept| {
            let removed = kept.number == number;
            if let (true, Some((comment, posted_by))) = (removed, &kept.written) {
                let record = (*posted_by, comment.written_at);
                self.records.borrow_mut().push(record);
            }
            !removed
        });
    }

    /// Makes every call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    pub fn comments(&self) -> Vec<KeptComment> {
        self.comments.borrow().clone()
    }

    fn keep(
        &self,
        post: PostNumber,
        hangs_under: Option<i64>,
        state: CommentState,
        written: Option<(NewComment, MemberId)>,
    ) -> i64 {
        let mut comments = self.comments.borrow_mut();
        let number = comments.last().map_or(0, |last| last.number) + 1;
        comments.push(KeptComment {
            number,
            post,
            hangs_under,
            written,
            state,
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

    /// The **Post** and the place of a **Reply** sent to `number`.
    fn judge_reply(&self, number: i64) -> Result<(PostNumber, ReplyPlace), NotWritten> {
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
        let hangs_under = answered.hangs_under();
        let replies = self.comments.borrow();
        let replies = replies
            .iter()
            .filter(|kept| kept.hangs_under == Some(hangs_under));
        answered.judge(replies.count())?;
        let place = ReplyPlace {
            hangs_under,
            sent_to: number,
        };
        Ok((kept.post, place))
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
        let records = self.records.borrow();
        let counted: Vec<_> = written
            .chain(records.iter().copied())
            .filter(|(_, at)| *at > after)
            .collect();
        CountedPosts {
            across_the_site: counted.iter().map(|(_, at)| *at).collect(),
            by_the_member: counted
                .iter()
                .filter(|(by, _)| *by == member_id)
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
                .judge_reply(number)
                .map(|(post, place)| (post, Some(place))),
        };
        let (post, reply) = match judged {
            Ok(place) => place,
            Err(refused) => return Ok(Err(refused)),
        };
        if let Some(earlier) = self.earlier(comment, post, reply, posted_by) {
            return Ok(Err(NotWritten::AlreadyWritten(earlier)));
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
