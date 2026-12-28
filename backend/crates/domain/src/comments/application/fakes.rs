//! A handwritten in-memory fake of the port, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use super::ports::{CommentRepository, NewComment, NotWritten, ReplyPlace, SentTo, WrittenComment};
use crate::comments::{AnsweredComment, CommentState, StoredComment};
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::PostNumber;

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
        let number = i64::try_from(comments.len()).unwrap_or(i64::MAX) + 1;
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
}

impl CommentRepository for InMemoryComments {
    async fn write(
        &self,
        comment: &NewComment,
        sent_to: SentTo,
        posted_by: MemberId,
    ) -> Result<Result<WrittenComment, NotWritten>, RepositoryError> {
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
        Ok(judged.map(|(post, reply)| WrittenComment {
            number: self.keep(
                post,
                reply.map(|place| place.hangs_under),
                CommentState::Shown,
                Some((comment.clone(), posted_by)),
            ),
            post,
            reply,
        }))
    }
}
