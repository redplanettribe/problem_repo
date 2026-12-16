//! Handwritten in-memory fakes of the ports, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{
    CheckBeginning, HostAnswer, NewRepositoryCheck, ProposalProblem, PublicRepository,
    RepositoryCheckRepository, RepositoryHosts,
};
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::{CapsInForce, StoredPosts};
use crate::solutions::RepositoryAddress;

/// A check as the fake keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredCheck {
    pub id: Uuid,
    pub member_id: MemberId,
    pub checked_at: OffsetDateTime,
    /// What the host answered, when it answered a public **Repository**.
    pub answer: Option<PublicRepository>,
}

/// The checks of **Repositories** and the **Problems** anyone can see, kept in memory. It can
/// be told to fail.
#[derive(Default)]
pub struct InMemoryChecks {
    problems: Vec<ProposalProblem>,
    /// The **Members** who left the site.
    departed: Vec<MemberId>,
    checks: RefCell<Vec<StoredCheck>>,
    failing: Cell<bool>,
    member_leaves_meanwhile: Cell<bool>,
}

impl InMemoryChecks {
    /// Makes the **Member** leave the site, and their checks with them, while the host answers.
    pub fn let_the_member_leave_meanwhile(&self) {
        self.member_leaves_meanwhile.set(true);
    }

    /// Keeps a **Problem** anyone can see.
    pub fn with_problem(mut self, number: i64, title: &str) -> Self {
        self.problems.push(ProposalProblem {
            number,
            title: title.to_owned(),
        });
        self
    }

    /// Takes the **Member** `member_id` off the site.
    pub fn without_member(mut self, member_id: MemberId) -> Self {
        self.departed.push(member_id);
        self
    }

    /// Keeps a check `member_id` asked for at each moment of `at`, which found nothing.
    pub fn with_checks_at(
        self,
        member_id: MemberId,
        at: impl IntoIterator<Item = OffsetDateTime>,
    ) -> Self {
        let checks = at.into_iter().map(|checked_at| StoredCheck {
            id: Uuid::nil(),
            member_id,
            checked_at,
            answer: None,
        });
        self.checks.borrow_mut().extend(checks);
        self
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every check kept, in the order they were stored.
    pub fn checks(&self) -> Vec<StoredCheck> {
        self.checks.borrow().clone()
    }

    /// When each check kept was asked for, in the order they were stored.
    pub fn checked_at(&self) -> Vec<OffsetDateTime> {
        self.checks
            .borrow()
            .iter()
            .map(|check| check.checked_at)
            .collect()
    }

    fn check(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }
}

impl RepositoryCheckRepository for InMemoryChecks {
    async fn visible_problem(
        &self,
        number: i64,
    ) -> Result<Option<ProposalProblem>, RepositoryError> {
        self.check()?;
        Ok(self
            .problems
            .iter()
            .find(|problem| problem.number == number)
            .cloned())
    }

    async fn begin(
        &self,
        check: &NewRepositoryCheck,
        caps: &CapsInForce,
    ) -> Result<CheckBeginning, RepositoryError> {
        self.check()?;
        if self.departed.contains(&check.member_id) {
            return Ok(CheckBeginning::NoMember);
        }
        let by_the_member: Vec<_> = self
            .checks
            .borrow()
            .iter()
            .filter(|stored| stored.member_id == check.member_id)
            .map(|stored| stored.checked_at)
            .collect();
        let judged = caps.judge(StoredPosts {
            across_the_site: &[],
            by_the_member: &by_the_member,
        });
        if let Err(reached) = judged {
            return Ok(CheckBeginning::CapReached(reached));
        }
        self.checks.borrow_mut().push(StoredCheck {
            id: check.id,
            member_id: check.member_id,
            checked_at: check.checked_at,
            answer: None,
        });
        Ok(CheckBeginning::Begun)
    }

    async fn keep_answer(
        &self,
        check_id: Uuid,
        repository: &PublicRepository,
    ) -> Result<bool, RepositoryError> {
        self.check()?;
        let mut checks = self.checks.borrow_mut();
        if self.member_leaves_meanwhile.get() {
            checks.clear();
        }
        let Some(check) = checks.iter_mut().find(|check| check.id == check_id) else {
            return Ok(false);
        };
        check.answer = Some(repository.clone());
        Ok(true)
    }

    async fn delete_checks(
        &self,
        checked_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.check()?;
        self.checks
            .borrow_mut()
            .retain(|check| check.checked_at > checked_at_or_before);
        Ok(())
    }
}

/// Hosts that give every **Repository** the one answer they were told to, and remember what
/// they were asked.
pub struct FakeHosts {
    answer: HostAnswer,
    asked: RefCell<Vec<RepositoryAddress>>,
}

impl FakeHosts {
    /// Hosts that answer `answer`.
    pub fn answering(answer: HostAnswer) -> Self {
        Self {
            answer,
            asked: RefCell::default(),
        }
    }

    /// The path of every **Repository** they were asked for, in order.
    pub fn asked(&self) -> Vec<String> {
        self.asked
            .borrow()
            .iter()
            .map(|address| address.path().to_owned())
            .collect()
    }
}

impl RepositoryHosts for FakeHosts {
    async fn ask(&self, address: &RepositoryAddress) -> HostAnswer {
        self.asked.borrow_mut().push(address.clone());
        self.answer.clone()
    }
}
