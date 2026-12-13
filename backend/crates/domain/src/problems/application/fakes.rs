//! A handwritten in-memory fake of the ports, for the use cases' unit tests, and the Members
//! and the Problem the tests of a **Vote** share.

// The shared fixtures set up what a test needs, and a failure there is the test's failure.
#![allow(clippy::unwrap_used)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use pollster::block_on;
use time::OffsetDateTime;
use uuid::Uuid;

use super::hide_problem::hide_problem;
use super::ports::{
    CountedPosts, EarlierProblem, Posting, ProblemRepository, ProblemState, VoteRepository,
    VotedProblem, Voting,
};
use super::post_problem::{PostingRequest, post_problem};
use super::vote_request::VoteRequest;
use crate::members::application::RepositoryError;
use crate::members::application::fakes::{InMemoryMembers, InMemoryOperator, NOW, address, member};
use crate::members::{Block, Member, MemberId};
use crate::problems::{CapsInForce, Hiding, Problem};
use crate::reports::ReportReason;

/// A **Problem** a **Member** posted, as the fake keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub number: i64,
    pub problem: Problem,
    pub posted_by: MemberId,
}

/// The state of each **Problem**, by number, the ones **Members** posted and the **Votes** on
/// them, kept in memory. It can be told to fail, and that a **Member** left the site.
#[derive(Default)]
pub struct InMemoryProblems {
    states: RefCell<BTreeMap<i64, ProblemState>>,
    posts: RefCell<Vec<Post>>,
    votes: RefCell<Vec<(i64, MemberId)>>,
    departed: RefCell<Vec<MemberId>>,
    failing: Cell<bool>,
}

impl InMemoryProblems {
    /// Keeps a **Problem** numbered `number` in `state`.
    pub fn with_problem(self, number: i64, state: ProblemState) -> Self {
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

    /// Every **Problem** posted, in the order it was stored.
    pub fn posts(&self) -> Vec<Post> {
        self.posts.borrow().clone()
    }

    /// Every **Vote**, as the number of the **Problem** and the **Member** who holds it, in the
    /// order it was cast.
    pub fn votes(&self) -> Vec<(i64, MemberId)> {
        self.votes.borrow().clone()
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every **Problem's** number and state, in order of number.
    pub fn states(&self) -> Vec<(i64, ProblemState)> {
        self.states
            .borrow()
            .iter()
            .map(|(number, state)| (*number, state.clone()))
            .collect()
    }

    /// When each **Problem** posted after `after` was posted, across the site and by
    /// `member_id`.
    fn counted(&self, member_id: MemberId, after: OffsetDateTime) -> CountedPosts {
        let posted_at = |by: Option<MemberId>| -> Vec<_> {
            self.posts
                .borrow()
                .iter()
                .filter(|post| by.is_none_or(|by| post.posted_by == by))
                .map(|post| post.problem.created_at())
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
    fn votable(&self, number: i64, member_id: MemberId) -> Result<VotedProblem, Voting> {
        if self.departed.borrow().contains(&member_id) {
            return Err(Voting::NoMember);
        }
        if self.states.borrow().get(&number) != Some(&ProblemState::Shown) {
            return Err(Voting::NoProblem);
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

    /// Moves the **Problem** numbered `number` from a state `from` accepts to `to`, and
    /// answers whether it did.
    fn change(&self, number: i64, from: impl Fn(&ProblemState) -> bool, to: ProblemState) -> bool {
        match self.states.borrow_mut().get_mut(&number) {
            Some(stored) if from(stored) => {
                *stored = to;
                true
            }
            _ => false,
        }
    }
}

impl ProblemRepository for InMemoryProblems {
    async fn state(&self, number: i64) -> Result<Option<ProblemState>, RepositoryError> {
        self.check()?;
        Ok(self.states.borrow().get(&number).cloned())
    }

    async fn hide(&self, number: i64, hiding: &Hiding) -> Result<bool, RepositoryError> {
        self.check()?;
        let shown = |state: &ProblemState| *state == ProblemState::Shown;
        Ok(self.change(number, shown, ProblemState::Hidden(hiding.clone())))
    }

    async fn unhide(&self, number: i64) -> Result<bool, RepositoryError> {
        self.check()?;
        let hidden = |state: &ProblemState| matches!(state, ProblemState::Hidden(_));
        Ok(self.change(number, hidden, ProblemState::Shown))
    }

    async fn post(
        &self,
        problem: &Problem,
        posted_by: MemberId,
        caps: &CapsInForce,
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
        let number = self.states.borrow().keys().max().map_or(1, |last| last + 1);
        self.states.borrow_mut().insert(number, ProblemState::Shown);
        self.posts.borrow_mut().push(Post {
            number,
            problem: problem.clone(),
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
}

impl VoteRepository for InMemoryProblems {
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        _cast_at: OffsetDateTime,
    ) -> Result<Voting, RepositoryError> {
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

    async fn withdraw(&self, number: i64, member_id: MemberId) -> Result<Voting, RepositoryError> {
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

    async fn remove_every_vote_of(&self, member_id: MemberId) -> Result<u64, RepositoryError> {
        self.check()?;
        let mut votes = self.votes.borrow_mut();
        let before = votes.len();
        votes.retain(|(_, voter)| *voter != member_id);
        Ok(u64::try_from(before - votes.len()).unwrap())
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
    };
    let operator = InMemoryOperator::default();
    block_on(post_problem(&site(), &problems, &operator, posting, NOW)).unwrap();
    problems
}

/// Hides the **Problem** numbered 1.
pub fn hide_the_first(problems: &InMemoryProblems) {
    let hiding = Hiding::new(ReportReason::SpamOrAdvertising, "", NOW);
    block_on(hide_problem(problems, 1, &hiding)).unwrap();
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
