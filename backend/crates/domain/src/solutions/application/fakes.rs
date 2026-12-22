//! Handwritten in-memory fakes of the ports, for the use cases' unit tests.

#![allow(clippy::unwrap_used)]

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};

use time::OffsetDateTime;
use uuid::Uuid;

use super::ports::{
    Addressing, CheckBeginning, ExistingSolution, HostAnswer, NamedSolution, NewAddressStatement,
    NewRepositoryCheck, NewSolution, PostingWithNewProblem, ProposalProblem, PublicCheck,
    PublicRepository, RemovedSolution, RepositoryCheckRepository, RepositoryHosts, SolutionContent,
    SolutionEditing, SolutionPosting, SolutionRemoving, SolutionRepository, SolutionState,
    SolutionVoteRepository, Withdrawal,
};
use crate::images::ImageKey;
use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::application::fakes::{CATEGORIES, InMemoryProblems, TagRows};
use crate::problems::application::{CountedPosts, Posting, ProblemRepository, Voting};
use crate::problems::{
    CapsInForce, CategoryChoice, Hiding, ListedRemoval, NewTagCap, PostKind, Problem,
    RemovalRecord, Remover, StoredPosts, Tag, Tags,
};
use crate::reports::ReportReason;
use crate::solutions::{AddressStatement, RepositoryAddress, RepositoryHost, SolutionText};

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

    async fn delete_check(&self, check_id: Uuid) -> Result<(), RepositoryError> {
        self.check()?;
        self.checks
            .borrow_mut()
            .retain(|check| check.id != check_id);
        Ok(())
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
/// they were asked, which is nothing when that answer is [`HostAnswer::NotAsked`].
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
        if self.answer != HostAnswer::NotAsked {
            self.asked.borrow_mut().push(address.clone());
        }
        self.answer.clone()
    }
}

/// A **Solution** as the fake keeps it.
struct KeptSolution {
    number: i64,
    solution: NewSolution,
    /// Each **Problem** it addresses, by its number, and the statement that it does.
    statements: Vec<(i64, AddressStatement)>,
    /// What a maintainer recorded, while it is **Hidden**.
    hiding: Option<Hiding>,
}

impl KeptSolution {
    fn state(&self) -> SolutionState {
        let hiding = self.hiding.clone();
        hiding.map_or(SolutionState::Shown, SolutionState::Hidden)
    }

    fn named(&self) -> NamedSolution {
        NamedSolution {
            number: self.number,
            name: self.solution.content.text.name().to_owned(),
        }
    }
}

/// The **Solutions** on the site, kept in memory, each with the statements of the **Problems** it
/// addresses, and the log of statements. It can be told that the **Problem**, the **Member** or
/// the **Repository** changes between the checks and the write, and to fail.
#[derive(Default)]
pub struct InMemorySolutions {
    solutions: RefCell<Vec<KeptSolution>>,
    /// Who made each statement the cap counts, and when.
    logged: RefCell<Vec<(MemberId, OffsetDateTime)>>,
    /// What each **Removed** one left.
    records: RefCell<Vec<RemovalRecord>>,
    /// The highest number kept taken although no **Solution** here had it.
    numbers_taken_through: Cell<i64>,
    /// How many **Reports** are about the first **Solution**.
    reports: Cell<u64>,
    /// The keys of the **Images** the first **Solution** holds.
    images: RefCell<Vec<ImageKey>>,
    votes: RefCell<Vec<(i64, MemberId)>>,
    tag_rows: TagRows,
    /// The **Problems** posted with a **Solution**, or before one, whose **Tags** are the pool
    /// such a post creates its own in.
    problems: InMemoryProblems,
    /// When each **Solution** marked edited last was, by its number.
    edited_at: RefCell<HashMap<i64, OffsetDateTime>>,
    /// The **Members** who left the site.
    departed: Vec<MemberId>,
    meanwhile: RefCell<Option<SolutionPosting>>,
    meanwhile_with_a_problem: RefCell<Option<PostingWithNewProblem>>,
    problem_not_yet_seen: Cell<bool>,
    meanwhile_addressing: Cell<Option<Addressing>>,
    failing: Cell<bool>,
}

impl InMemorySolutions {
    /// Keeps `solution`, whose poster said that it addresses the **Problem** numbered `problem`.
    pub fn with_solution(self, solution: NewSolution, problem: i64) -> Self {
        self.store(solution, problem);
        self
    }

    /// Keeps that the first **Solution** addresses the **Problem** numbered `problem` too, as
    /// `said_by` said at `said_at`, and nothing in the log.
    pub fn with_statement(
        self,
        problem: i64,
        said_by: Option<MemberId>,
        said_at: OffsetDateTime,
    ) -> Self {
        let statement = AddressStatement { said_by, said_at };
        if let Some(kept) = self.solutions.borrow_mut().first_mut() {
            kept.statements.push((problem, statement));
        }
        self
    }

    /// Keeps in the log a statement `member_id` made at each moment of `at`.
    pub fn with_logged_at(
        self,
        member_id: MemberId,
        at: impl IntoIterator<Item = OffsetDateTime>,
    ) -> Self {
        let logged = at.into_iter().map(|said_at| (member_id, said_at));
        self.logged.borrow_mut().extend(logged);
        self
    }

    /// Keeps the record of a **Removed** **Solution** `member_id` posted at each moment of `at`.
    pub fn with_removed_at(
        self,
        member_id: MemberId,
        at: impl IntoIterator<Item = OffsetDateTime>,
    ) -> Self {
        for posted_at in at {
            let record = RemovalRecord::new(
                PostKind::Solution,
                self.next_number(),
                posted_at,
                Some(member_id),
                None,
                Remover::Poster(member_id),
                posted_at,
            );
            self.records.borrow_mut().push(record);
        }
        self
    }

    /// Keeps a row for the **Tag** folded as `folded`, which no **Solution** here carries.
    pub fn with_tag(self, folded: &str) -> Self {
        self.tag_rows.folded.borrow_mut().insert(folded.to_owned());
        self
    }

    /// Logs a **Tag** created by `member_id` at each moment of `at`, on whichever kind of post.
    pub fn with_tags_created(
        self,
        member_id: MemberId,
        at: impl IntoIterator<Item = OffsetDateTime>,
    ) -> Self {
        let created = at.into_iter().map(|created_at| (member_id, created_at));
        self.tag_rows.creations.borrow_mut().extend(created);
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

    /// Keeps `count` **Reports** about the first **Solution**.
    pub fn with_reports(self, count: u64) -> Self {
        self.reports.set(count);
        self
    }

    /// Keeps an **Image** keyed `key` on the first **Solution**.
    pub fn with_image(self, key: ImageKey) -> Self {
        self.images.borrow_mut().push(key);
        self
    }

    /// Takes the **Member** `member_id` off the site, for an edit or a removal.
    pub fn without_member(mut self, member_id: MemberId) -> Self {
        self.departed.push(member_id);
        self
    }

    /// When the **Solution** numbered `number` was last edited, if it was.
    pub fn edited_at(&self, number: i64) -> Option<OffsetDateTime> {
        self.edited_at.borrow().get(&number).copied()
    }

    /// Makes every **Solution** it keeps **Hidden**.
    pub fn all_hidden(self) -> Self {
        for kept in self.solutions.borrow_mut().iter_mut() {
            let hiding = Hiding::new(ReportReason::Other, "", kept.solution.posted_at);
            kept.hiding = Some(hiding);
        }
        self
    }

    /// Makes the next post store nothing and answer `outcome`, as when the site changed after
    /// the checks before it.
    pub fn meanwhile(self, outcome: SolutionPosting) -> Self {
        *self.meanwhile.borrow_mut() = Some(outcome);
        self
    }

    /// Makes the next post with a new **Problem** store nothing and answer `outcome`.
    pub fn meanwhile_with_a_problem(self, outcome: PostingWithNewProblem) -> Self {
        *self.meanwhile_with_a_problem.borrow_mut() = Some(outcome);
        self
    }

    /// Makes the next look for the **Problem** a **Member** already posted find none, as when the
    /// same form, sent at once, stores it just after.
    pub fn problem_not_yet_seen(&self) {
        self.problem_not_yet_seen.set(true);
    }

    /// Keeps `problems` as the ones on the site when a **Solution** is posted with a new one.
    pub fn beside(mut self, problems: InMemoryProblems) -> Self {
        self.problems = problems;
        self
    }

    /// The **Problems** on the site, those posted with a **Solution** included.
    pub const fn problems(&self) -> &InMemoryProblems {
        &self.problems
    }

    /// Makes the next statement store nothing and answer `outcome`.
    pub fn meanwhile_addressing(self, outcome: Addressing) -> Self {
        self.meanwhile_addressing.set(Some(outcome));
        self
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every **Solution** kept and the **Problems** it addresses, in the order they were stored.
    pub fn solutions(&self) -> Vec<(NewSolution, Vec<i64>)> {
        self.solutions
            .borrow()
            .iter()
            .map(|kept| {
                let problems = kept.statements.iter().map(|(problem, _)| *problem);
                (kept.solution.clone(), problems.collect())
            })
            .collect()
    }

    /// The number and the state of every **Solution** kept, in the order they were stored.
    pub fn states(&self) -> Vec<(i64, SolutionState)> {
        self.solutions
            .borrow()
            .iter()
            .map(|kept| (kept.number, kept.state()))
            .collect()
    }

    /// The record of each **Removed** **Solution**, in the order they were stored.
    pub fn records(&self) -> Vec<RemovalRecord> {
        self.records.borrow().clone()
    }

    /// The **Problems** the first **Solution** addresses and each statement of it, in the order
    /// they were stored.
    pub fn statements(&self) -> Vec<(i64, AddressStatement)> {
        self.solutions
            .borrow()
            .first()
            .map(|kept| kept.statements.clone())
            .unwrap_or_default()
    }

    /// Every **Vote**, as the number of the **Solution** and the **Member** who holds it, in the
    /// order they were cast.
    pub fn votes(&self) -> Vec<(i64, MemberId)> {
        self.votes.borrow().clone()
    }

    /// Who made each statement in the log, and when, in the order they were stored.
    pub fn logged(&self) -> Vec<(MemberId, OffsetDateTime)> {
        self.logged.borrow().clone()
    }

    /// The number the next **Solution** takes: one never given before, a **Removed** one's
    /// included.
    fn next_number(&self) -> i64 {
        let given = self.solutions.borrow().len() + self.records.borrow().len();
        let given = i64::try_from(given).unwrap_or(i64::MAX);
        given
            .max(self.numbers_taken_through.get())
            .saturating_add(1)
    }

    /// Stores `solution` with its poster's statement about `problem`, and answers its number.
    fn store(&self, solution: NewSolution, problem: i64) -> i64 {
        let number = self.next_number();
        let statements = vec![(problem, said_by_its_poster(&solution))];
        self.solutions.borrow_mut().push(KeptSolution {
            number,
            solution,
            statements,
            hiding: None,
        });
        number
    }

    fn existing(
        &self,
        repository: &PublicRepository,
        problem: Option<i64>,
    ) -> Option<ExistingSolution> {
        self.solutions
            .borrow()
            .iter()
            .find(|kept| {
                let stored = &kept.solution.repository;
                (stored.host, stored.host_repository_id)
                    == (repository.host, repository.host_repository_id)
            })
            .map(|kept| ExistingSolution {
                solution: kept.named(),
                hidden: kept.hiding.is_some(),
                statement: problem.and_then(|problem| statement_of(&kept.statements, problem)),
            })
    }

    /// Deletes the **Solution** at `index` with its **Votes**, statements, **Reports** and
    /// **Images**, and keeps the record `record` builds of it. Answers what went.
    fn erase(
        &self,
        index: usize,
        record: impl FnOnce(&KeptSolution) -> RemovalRecord,
    ) -> RemovedSolution {
        let kept = self.solutions.borrow_mut().remove(index);
        self.records.borrow_mut().push(record(&kept));
        let mut votes = self.votes.borrow_mut();
        let held = votes.len();
        votes.retain(|(on, _)| *on != kept.number);
        RemovedSolution {
            votes: u64::try_from(held - votes.len()).unwrap_or(u64::MAX),
            statements: u64::try_from(kept.statements.len()).unwrap_or(u64::MAX),
            reports: self.reports.take(),
            images: self.images.take(),
        }
    }

    /// Runs `write` on the statements of the **Solution** numbered `number`, if anyone can see
    /// it.
    fn on_statements<T>(
        &self,
        number: i64,
        write: impl FnOnce(&mut Vec<(i64, AddressStatement)>) -> T,
    ) -> Option<T> {
        let mut solutions = self.solutions.borrow_mut();
        let kept = solutions.iter_mut().find(|kept| kept.number == number)?;
        kept.hiding.is_none().then(|| write(&mut kept.statements))
    }

    /// The **Solution** numbered `number` if anyone can see it, or why a **Vote** on it by
    /// `member_id` changes nothing.
    fn votable(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<NamedSolution, Voting<NamedSolution>> {
        if self.departed.contains(&member_id) {
            return Err(Voting::NoMember);
        }
        self.solutions
            .borrow()
            .iter()
            .find(|kept| kept.number == number && kept.hiding.is_none())
            .map(KeptSolution::named)
            .ok_or(Voting::NoPost)
    }

    fn check(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }
}

/// A **Solution** `posted_by` posted at `posted_at`.
pub fn a_solution_by(posted_by: MemberId, posted_at: OffsetDateTime) -> NewSolution {
    NewSolution {
        id: Uuid::from_u128(9),
        repository: PublicRepository {
            host: RepositoryHost::GitHub,
            host_repository_id: 42,
            path: "Ana/mapa".to_owned(),
            licence: Some("MIT".to_owned()),
        },
        content: SolutionContent {
            text: SolutionText::new("Mapa", "Shows it.", None).unwrap(),
            categories: CategoryChoice::new(&["otro"], &CATEGORIES).unwrap(),
            tags: Tags::default(),
        },
        posted_by,
        posted_at,
    }
}

/// The statement posting `solution` makes.
fn said_by_its_poster(solution: &NewSolution) -> AddressStatement {
    AddressStatement {
        said_by: Some(solution.posted_by),
        said_at: solution.posted_at,
    }
}

fn statement_of(statements: &[(i64, AddressStatement)], problem: i64) -> Option<AddressStatement> {
    statements
        .iter()
        .find(|(about, _)| *about == problem)
        .map(|(_, statement)| *statement)
}

/// The folded forms of `tags`, in order, to compare two as sets.
fn folded(tags: &Tags) -> BTreeSet<&str> {
    tags.as_slice().iter().map(Tag::folded).collect()
}

impl SolutionRepository for InMemorySolutions {
    async fn category_slugs(&self) -> Result<Vec<String>, RepositoryError> {
        self.check()?;
        Ok(CATEGORIES.map(str::to_owned).to_vec())
    }

    async fn with_repository(
        &self,
        repository: &PublicRepository,
        problem: Option<i64>,
    ) -> Result<Option<ExistingSolution>, RepositoryError> {
        self.check()?;
        Ok(self.existing(repository, problem))
    }

    async fn post(
        &self,
        solution: &NewSolution,
        problem: i64,
        caps: &CapsInForce,
        new_tags: &NewTagCap,
    ) -> Result<SolutionPosting, RepositoryError> {
        self.check()?;
        if let Some(outcome) = self.meanwhile.borrow_mut().take() {
            return Ok(outcome);
        }
        if let Some(existing) = self.existing(&solution.repository, Some(problem)) {
            return Ok(SolutionPosting::AlreadyASolution(existing));
        }
        let counted = self
            .counted_posts(solution.posted_by, caps.counted_after())
            .await?;
        let fills_site_cap = match caps.judge(counted.stored()) {
            Ok(fills_site_cap) => fills_site_cap,
            Err(reached) => return Ok(SolutionPosting::CapReached(reached)),
        };
        let created = self.tag_rows.create(
            &solution.content.tags,
            solution.posted_by,
            new_tags,
            solution.posted_at,
        );
        if let Err(reached) = created {
            return Ok(SolutionPosting::TagCapReached(reached));
        }
        Ok(SolutionPosting::Posted {
            number: self.store(solution.clone(), problem),
            fills_site_cap,
        })
    }

    async fn problem_already_posted(
        &self,
        posted_by: MemberId,
        problem: &Problem,
    ) -> Result<Option<i64>, RepositoryError> {
        self.check()?;
        if self.problem_not_yet_seen.take() {
            return Ok(None);
        }
        let posts = self.problems.posts();
        let same = posts.iter().rev().find(|post| {
            post.posted_by == posted_by
                && post.problem.title() == problem.title()
                && post.problem.description() == problem.description()
        });
        Ok(same.map(|post| post.number))
    }

    async fn post_with_new_problem(
        &self,
        solution: &NewSolution,
        problem: &Problem,
        caps: &CapsInForce,
        new_tags: &NewTagCap,
    ) -> Result<PostingWithNewProblem, RepositoryError> {
        self.check()?;
        if let Some(outcome) = self.meanwhile_with_a_problem.borrow_mut().take() {
            return Ok(outcome);
        }
        let posted_by = solution.posted_by;
        let earlier = self.problem_already_posted(posted_by, problem).await?;
        if let Some(existing) = self.existing(&solution.repository, earlier) {
            return Ok(PostingWithNewProblem::AlreadyASolution(existing));
        }
        let counted = self.counted_posts(posted_by, caps.counted_after()).await?;
        let fills_solution_cap = match caps.judge(counted.stored()) {
            Ok(fills_site_cap) => fills_site_cap,
            Err(reached) => return Ok(PostingWithNewProblem::SolutionCapReached(reached)),
        };
        let SolutionContent {
            categories, tags, ..
        } = &solution.content;
        let posting = self
            .problems
            .post(problem, categories, tags, posted_by, caps, new_tags)
            .await?;
        Ok(match posting {
            Posting::Posted {
                number,
                fills_site_cap,
            } => PostingWithNewProblem::Posted {
                solution: self.store(solution.clone(), number),
                fills_solution_cap,
                problem: number,
                fills_problem_cap: fills_site_cap,
            },
            Posting::AlreadyPosted(earlier) => {
                PostingWithNewProblem::ProblemAlreadyPosted(earlier.number)
            }
            Posting::CapReached(reached) => PostingWithNewProblem::ProblemCapReached(reached),
            Posting::TagCapReached(reached) => PostingWithNewProblem::TagCapReached(reached),
            Posting::NoMember => PostingWithNewProblem::NoMember,
        })
    }

    async fn edit(
        &self,
        number: i64,
        edited_by: MemberId,
        content: Option<&SolutionContent>,
        edited_at: OffsetDateTime,
        new_tags: &NewTagCap,
    ) -> Result<SolutionEditing, RepositoryError> {
        self.check()?;
        if self.departed.contains(&edited_by) {
            return Ok(SolutionEditing::NoMember);
        }
        let mut solutions = self.solutions.borrow_mut();
        let theirs = solutions
            .iter_mut()
            .find(|kept| kept.number == number && kept.solution.posted_by == edited_by);
        let Some(KeptSolution {
            solution, hiding, ..
        }) = theirs
        else {
            return Ok(SolutionEditing::NoSolution);
        };
        if hiding.is_some() {
            return Ok(SolutionEditing::Hidden);
        }
        let Some(content) = content else {
            return Ok(SolutionEditing::Refused);
        };
        let stored = &solution.content;
        if stored.text == content.text
            && stored.categories == content.categories
            && folded(&stored.tags) == folded(&content.tags)
        {
            return Ok(SolutionEditing::Unchanged);
        }
        let created = self
            .tag_rows
            .create(&content.tags, edited_by, new_tags, edited_at);
        if let Err(reached) = created {
            return Ok(SolutionEditing::TagCapReached(reached));
        }
        solution.content = content.clone();
        self.edited_at.borrow_mut().insert(number, edited_at);
        Ok(SolutionEditing::Edited)
    }

    async fn state(&self, number: i64) -> Result<Option<SolutionState>, RepositoryError> {
        self.check()?;
        Ok(self
            .solutions
            .borrow()
            .iter()
            .find(|kept| kept.number == number)
            .map(KeptSolution::state))
    }

    async fn hide(&self, number: i64, hiding: &Hiding) -> Result<bool, RepositoryError> {
        self.check()?;
        let mut solutions = self.solutions.borrow_mut();
        let shown = solutions
            .iter_mut()
            .find(|kept| kept.number == number && kept.hiding.is_none());
        Ok(shown
            .map(|kept| kept.hiding = Some(hiding.clone()))
            .is_some())
    }

    async fn unhide(&self, number: i64) -> Result<bool, RepositoryError> {
        self.check()?;
        let mut solutions = self.solutions.borrow_mut();
        let kept = solutions.iter_mut().find(|kept| kept.number == number);
        Ok(kept.and_then(|kept| kept.hiding.take()).is_some())
    }

    async fn remove(
        &self,
        number: i64,
        remover: Remover,
        removed_at: OffsetDateTime,
    ) -> Result<SolutionRemoving, RepositoryError> {
        self.check()?;
        if let Some(member_id) = remover.poster() {
            if self.departed.contains(&member_id) {
                return Ok(SolutionRemoving::NoMember);
            }
            let recorded =
                self.records.borrow().iter().any(|record| {
                    record.number() == number && record.posted_by() == Some(member_id)
                });
            if recorded {
                return Ok(SolutionRemoving::AlreadyRemoved);
            }
        }
        let theirs = self.solutions.borrow().iter().position(|kept| {
            kept.number == number
                && remover
                    .poster()
                    .is_none_or(|poster| poster == kept.solution.posted_by)
        });
        let Some(index) = theirs else {
            return Ok(SolutionRemoving::NoSolution);
        };
        let removed = self.erase(index, |kept| {
            RemovalRecord::new(
                PostKind::Solution,
                number,
                kept.solution.posted_at,
                Some(kept.solution.posted_by),
                kept.hiding.as_ref(),
                remover,
                removed_at,
            )
        });
        Ok(SolutionRemoving::Removed(removed))
    }

    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError> {
        self.check()?;
        let stored = self
            .solutions
            .borrow()
            .iter()
            .position(|kept| kept.number == removal.number);
        let Some(index) = stored else {
            return Ok(false);
        };
        self.erase(index, |kept| {
            RemovalRecord::again(
                PostKind::Solution,
                kept.solution.posted_at,
                Some(kept.solution.posted_by),
                kept.hiding.as_ref(),
                removal,
            )
        });
        Ok(true)
    }

    async fn keep_numbers_taken_through(&self, number: i64) -> Result<(), RepositoryError> {
        self.check()?;
        let taken = self.numbers_taken_through.get().max(number);
        self.numbers_taken_through.set(taken);
        Ok(())
    }

    async fn forget_posters_before(
        &self,
        posted_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.check()?;
        for record in self.records.borrow_mut().iter_mut() {
            if record.posted_at() < posted_before {
                record.forget_poster();
            }
        }
        Ok(())
    }

    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError> {
        self.check()?;
        let solutions = self.solutions.borrow();
        let records = self.records.borrow();
        let posted: Vec<_> = solutions
            .iter()
            .map(|kept| (Some(kept.solution.posted_by), kept.solution.posted_at))
            .chain(
                records
                    .iter()
                    .map(|record| (record.posted_by(), record.posted_at())),
            )
            .filter(|(_, posted_at)| *posted_at > after)
            .collect();
        Ok(CountedPosts {
            across_the_site: posted.iter().map(|(_, posted_at)| *posted_at).collect(),
            by_the_member: posted
                .iter()
                .filter(|(posted_by, _)| *posted_by == Some(member_id))
                .map(|(_, posted_at)| *posted_at)
                .collect(),
        })
    }

    async fn say_it_addresses(
        &self,
        statement: &NewAddressStatement,
        caps: &CapsInForce,
    ) -> Result<Addressing, RepositoryError> {
        self.check()?;
        if let Some(outcome) = self.meanwhile_addressing.take() {
            return Ok(outcome);
        }
        let logged = self
            .counted_statements(statement.said_by, caps.counted_after())
            .await?;
        let addressing = self.on_statements(statement.solution, |statements| {
            if let Some(said) = statement_of(statements, statement.problem) {
                return Addressing::AlreadySaid(said);
            }
            let judged = caps.judge(StoredPosts {
                across_the_site: &[],
                by_the_member: &logged,
            });
            if let Err(reached) = judged {
                return Addressing::CapReached(reached);
            }
            let said = AddressStatement {
                said_by: Some(statement.said_by),
                said_at: statement.said_at,
            };
            statements.push((statement.problem, said));
            self.logged
                .borrow_mut()
                .push((statement.said_by, statement.said_at));
            Addressing::Said
        });
        Ok(addressing.unwrap_or(Addressing::NoSolution))
    }

    async fn counted_statements(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<Vec<OffsetDateTime>, RepositoryError> {
        self.check()?;
        Ok(self
            .logged
            .borrow()
            .iter()
            .filter(|(said_by, said_at)| *said_by == member_id && *said_at > after)
            .map(|(_, said_at)| *said_at)
            .collect())
    }

    async fn withdraw_statement(
        &self,
        member_id: MemberId,
        solution: i64,
        problem: i64,
    ) -> Result<Withdrawal, RepositoryError> {
        self.check()?;
        let withdrawal = self.on_statements(solution, |statements| {
            let Some(said) = statement_of(statements, problem) else {
                return Withdrawal::Withdrawn;
            };
            let standing = i64::try_from(statements.len()).unwrap_or(i64::MAX);
            if let Err(refusal) = said.may_be_withdrawn_by(member_id, standing) {
                return Withdrawal::Refused(refusal);
            }
            statements.retain(|(about, _)| *about != problem);
            Withdrawal::Withdrawn
        });
        Ok(withdrawal.unwrap_or(Withdrawal::NoSolution))
    }

    async fn delete_statement(&self, solution: i64, problem: i64) -> Result<bool, RepositoryError> {
        self.check()?;
        let mut solutions = self.solutions.borrow_mut();
        let Some(kept) = solutions.iter_mut().find(|kept| kept.number == solution) else {
            return Ok(false);
        };
        let before = kept.statements.len();
        kept.statements.retain(|(about, _)| *about != problem);
        Ok(kept.statements.len() < before)
    }

    async fn delete_logged_statements(
        &self,
        said_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        self.check()?;
        self.logged
            .borrow_mut()
            .retain(|(_, said_at)| *said_at > said_at_or_before);
        Ok(())
    }
}

impl SolutionVoteRepository for InMemorySolutions {
    async fn cast(
        &self,
        number: i64,
        member_id: MemberId,
        _cast_at: OffsetDateTime,
    ) -> Result<Voting<NamedSolution>, RepositoryError> {
        self.check()?;
        let solution = match self.votable(number, member_id) {
            Ok(solution) => solution,
            Err(nothing_changed) => return Ok(nothing_changed),
        };
        let vote = (number, member_id);
        if !self.votes.borrow().contains(&vote) {
            self.votes.borrow_mut().push(vote);
        }
        Ok(Voting::Done(solution))
    }

    async fn withdraw(
        &self,
        number: i64,
        member_id: MemberId,
    ) -> Result<Voting<NamedSolution>, RepositoryError> {
        self.check()?;
        let solution = match self.votable(number, member_id) {
            Ok(solution) => solution,
            Err(nothing_changed) => return Ok(nothing_changed),
        };
        self.votes
            .borrow_mut()
            .retain(|vote| *vote != (number, member_id));
        Ok(Voting::Done(solution))
    }
}
