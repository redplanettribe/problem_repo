//! Handwritten in-memory fakes of the ports, for the use cases' unit tests.

use std::cell::{Cell, RefCell};

use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{
    AddressStatement, CheckBeginning, ExistingSolution, HostAnswer, NewRepositoryCheck,
    NewSolution, ProposalProblem, PublicCheck, PublicRepository, RepositoryCheckRepository,
    RepositoryHosts, SolutionPosting, SolutionRepository,
};
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::application::CountedPosts;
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

    /// Keeps a check `member_id` asked for at `checked_at`, which found `repository` public.
    pub fn with_public(
        self,
        member_id: MemberId,
        repository: &PublicRepository,
        checked_at: OffsetDateTime,
    ) -> Self {
        self.checks.borrow_mut().push(StoredCheck {
            id: Uuid::nil(),
            member_id,
            checked_at,
            answer: Some(repository.clone()),
        });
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
        let by_the_member = self
            .counted_checks(check.member_id, caps.counted_after())
            .await?;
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

    async fn counted_checks(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<Vec<OffsetDateTime>, RepositoryError> {
        self.check()?;
        Ok(self
            .checks
            .borrow()
            .iter()
            .filter(|check| check.member_id == member_id && check.checked_at > after)
            .map(|check| check.checked_at)
            .collect())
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

    /// By the path the host gave alone: the fake keeps no other.
    async fn latest_public(
        &self,
        member_id: MemberId,
        address: &RepositoryAddress,
        after: OffsetDateTime,
    ) -> Result<Option<PublicCheck>, RepositoryError> {
        self.check()?;
        Ok(self
            .checks
            .borrow()
            .iter()
            .filter(|check| check.member_id == member_id && check.checked_at > after)
            .filter_map(|check| {
                Some(PublicCheck {
                    repository: check.answer.clone()?,
                    checked_at: check.checked_at,
                })
            })
            .filter(|check| {
                check.repository.host == address.host()
                    && check.repository.path.eq_ignore_ascii_case(address.path())
            })
            .max_by_key(|check| check.checked_at))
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

/// The **Solutions** on the site, kept in memory, each with the numbers of the **Problems** it
/// addresses. It can be told that the **Problem**, the **Member** or the **Repository** changes
/// between the checks and the post, and to fail.
#[derive(Default)]
pub struct InMemorySolutions {
    solutions: RefCell<Vec<(NewSolution, Vec<i64>)>>,
    /// Who posted each **Removed** one, and when.
    removed: Vec<(MemberId, OffsetDateTime)>,
    hidden: Cell<bool>,
    meanwhile: RefCell<Option<SolutionPosting>>,
    failing: Cell<bool>,
}

impl InMemorySolutions {
    /// Keeps `solution`, which addresses the **Problem** numbered `problem`.
    pub fn with_solution(self, solution: NewSolution, problem: i64) -> Self {
        self.solutions.borrow_mut().push((solution, vec![problem]));
        self
    }

    /// Keeps the record of a **Removed** **Solution** `member_id` posted at each moment of `at`.
    pub fn with_removed_at(
        mut self,
        member_id: MemberId,
        at: impl IntoIterator<Item = OffsetDateTime>,
    ) -> Self {
        self.removed
            .extend(at.into_iter().map(|posted_at| (member_id, posted_at)));
        self
    }

    /// Makes every **Solution** it keeps **Hidden**.
    pub fn all_hidden(self) -> Self {
        self.hidden.set(true);
        self
    }

    /// Makes the next post store nothing and answer `outcome`, as when the site changed after
    /// the checks before it.
    pub fn meanwhile(self, outcome: SolutionPosting) -> Self {
        *self.meanwhile.borrow_mut() = Some(outcome);
        self
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every **Solution** kept and the **Problems** it addresses, in the order they were stored.
    pub fn solutions(&self) -> Vec<(NewSolution, Vec<i64>)> {
        self.solutions.borrow().clone()
    }

    fn existing(&self, repository: &PublicRepository, problem: i64) -> Option<ExistingSolution> {
        (1..)
            .zip(self.solutions.borrow().iter())
            .find(|(_, (solution, _))| {
                let stored = &solution.repository;
                (stored.host, stored.host_repository_id)
                    == (repository.host, repository.host_repository_id)
            })
            .map(|(number, (solution, problems))| ExistingSolution {
                number,
                hidden: self.hidden.get(),
                statement: problems.contains(&problem).then_some(AddressStatement {
                    said_by: Some(solution.posted_by),
                    said_at: solution.posted_at,
                }),
            })
    }

    fn check(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }
}

impl SolutionRepository for InMemorySolutions {
    async fn with_repository(
        &self,
        repository: &PublicRepository,
        problem: i64,
    ) -> Result<Option<ExistingSolution>, RepositoryError> {
        self.check()?;
        Ok(self.existing(repository, problem))
    }

    async fn post(
        &self,
        solution: &NewSolution,
        problem: i64,
        caps: &CapsInForce,
    ) -> Result<SolutionPosting, RepositoryError> {
        self.check()?;
        if let Some(outcome) = self.meanwhile.borrow_mut().take() {
            return Ok(outcome);
        }
        if let Some(existing) = self.existing(&solution.repository, problem) {
            return Ok(SolutionPosting::AlreadyASolution(existing));
        }
        let counted = self
            .counted_posts(solution.posted_by, caps.counted_after())
            .await?;
        let fills_site_cap = match caps.judge(counted.stored()) {
            Ok(fills_site_cap) => fills_site_cap,
            Err(reached) => return Ok(SolutionPosting::CapReached(reached)),
        };
        let mut solutions = self.solutions.borrow_mut();
        solutions.push((solution.clone(), vec![problem]));
        Ok(SolutionPosting::Posted {
            number: i64::try_from(solutions.len()).unwrap_or(i64::MAX),
            fills_site_cap,
        })
    }

    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError> {
        self.check()?;
        let solutions = self.solutions.borrow();
        let posted: Vec<_> = solutions
            .iter()
            .map(|(solution, _)| (solution.posted_by, solution.posted_at))
            .chain(self.removed.iter().copied())
            .filter(|(_, posted_at)| *posted_at > after)
            .collect();
        Ok(CountedPosts {
            across_the_site: posted.iter().map(|(_, posted_at)| *posted_at).collect(),
            by_the_member: posted
                .iter()
                .filter(|(posted_by, _)| *posted_by == member_id)
                .map(|(_, posted_at)| *posted_at)
                .collect(),
        })
    }
}
