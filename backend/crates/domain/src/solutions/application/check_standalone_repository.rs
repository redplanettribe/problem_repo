use time::OffsetDateTime;
use uuid::Uuid;

use super::ask_its_host::{Asked, AskedRepository, ask_its_host};
use super::caps::one_more_post_fits;
use super::check_repository::CheckRefusal;
use super::ports::{
    NamedSolution, PublicRepository, RepositoryCheckRepository, RepositoryHosts, SolutionRepository,
};
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};

/// A **Member** giving the address of a **Repository** on no **Problem's** page, the first step of
/// posting a **Solution** that starts from the **Repository**.
#[derive(Debug, Clone, Copy)]
pub struct StandaloneCheckRequest<'a> {
    /// The **Member** who would post it, logged in.
    pub member: &'a Member,
    /// The version of the **Privacy notice** in force.
    pub consent_version: u32,
    /// The id the check gets if it is stored.
    pub id: Uuid,
    /// The address of the **Repository** as the **Member** typed it.
    pub repository: &'a str,
}

/// What a check that was not refused found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StandaloneCheck {
    /// The **Repository** is public and no **Solution** yet, so the **Member** may go on to post
    /// it. What its host answered is stored for the second step.
    New(PublicRepository),
    /// The **Repository** is this **Solution**, which anyone can see: all that is left is to say
    /// that it addresses another **Problem**.
    AlreadyASolution(NamedSolution),
}

/// Why a check ended with nowhere to go on to.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StandaloneCheckError {
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept
    /// again first (ADR 0014).
    #[error("the Member's consent is to an older Privacy notice")]
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    #[error("the Member is Blocked")]
    Blocked,
    /// The **Repository** may not be posted. Never [`CheckRefusal::AlreadyAddresses`] nor
    /// [`CheckRefusal::StatementCapReached`], which are about a **Problem**.
    #[error("the Repository may not be posted")]
    Refused(#[source] CheckRefusal),
    /// The **Member** left the site meanwhile.
    #[error("the Member left the site")]
    NoMember,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Checks with its host, at `now`, that the **Repository** a **Member** gave the address of is
/// public, with no **Problem** named yet, and keeps the answer for the second step (spec #402,
/// "Posting, step by step"; ADR 0025).
///
/// It is [`check_repository`](super::check_repository) without the **Problem**: the same checks in
/// the same order, counted by the same cap. Then what the Repository is on the site: a **Hidden**
/// **Solution** is refused; one anyone can see is answered with where it is, whatever cap is
/// reached, since nothing is posted or said there yet; and a Repository that is none is refused
/// when a cap on posting one is reached, so that the Member is told before they write.
///
/// # Errors
///
/// [`StandaloneCheckError`], naming the first check that failed, or that the Member left the site
/// meanwhile, or that storage failed.
pub async fn check_standalone_repository<M, C, S, H>(
    members: &M,
    checks: &C,
    solutions: &S,
    hosts: &H,
    request: StandaloneCheckRequest<'_>,
    now: OffsetDateTime,
) -> Result<StandaloneCheck, StandaloneCheckError>
where
    M: MemberRepository,
    C: RepositoryCheckRepository,
    S: SolutionRepository,
    H: RepositoryHosts,
{
    let member = request.member;
    if !member.consent_is_current(request.consent_version) {
        return Err(StandaloneCheckError::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Err(StandaloneCheckError::Blocked);
    }
    let asked = AskedRepository {
        id: request.id,
        member,
        repository: request.repository,
    };
    let repository = match ask_its_host(checks, hosts, asked, now).await? {
        Asked::Public(repository) => repository,
        Asked::Refused(refusal) => return Err(StandaloneCheckError::Refused(refusal)),
        Asked::NoMember => return Err(StandaloneCheckError::NoMember),
    };
    match solutions.with_repository(&repository, None).await? {
        Some(existing) if existing.hidden => {
            Err(StandaloneCheckError::Refused(CheckRefusal::Hidden))
        }
        Some(existing) => Ok(StandaloneCheck::AlreadyASolution(existing.solution)),
        None => match one_more_post_fits(solutions, member, now).await? {
            Ok(()) => Ok(StandaloneCheck::New(repository)),
            Err(reached) => Err(StandaloneCheckError::Refused(
                CheckRefusal::PostingCapReached(reached),
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{FakeHosts, InMemoryChecks, InMemorySolutions, a_solution_by};
    use super::super::ports::HostAnswer;
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{InMemoryMembers, NOW, address, member};
    use crate::problems::{CapReached, Wait};
    use crate::reports::ReportReason;
    use crate::solutions::InvalidRepositoryAddress;

    /// The version of the **Privacy notice** the fake **Members** consented to.
    const IN_FORCE: u32 = 1;

    fn ana() -> Member {
        member(1, "ana")
    }

    fn beto() -> Member {
        member(2, "beto")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    /// Beto's **Solution**, posted days ago for the **Problem** numbered 1.
    fn betos_solution() -> InMemorySolutions {
        let days_ago = NOW - Duration::days(2);
        InMemorySolutions::default().with_solution(a_solution_by(beto().id(), days_ago), 1)
    }

    /// The **Repository** of [`betos_solution`].
    fn repository() -> PublicRepository {
        a_solution_by(beto().id(), NOW).repository
    }

    fn public() -> FakeHosts {
        FakeHosts::answering(HostAnswer::Public(repository()))
    }

    fn request(ana: &Member) -> StandaloneCheckRequest<'_> {
        StandaloneCheckRequest {
            member: ana,
            consent_version: IN_FORCE,
            id: Uuid::from_u128(7),
            repository: "https://github.com/ana/mapa",
        }
    }

    fn check(
        checks: &InMemoryChecks,
        solutions: &InMemorySolutions,
        hosts: &FakeHosts,
    ) -> Result<StandaloneCheck, StandaloneCheckError> {
        let ana = ana();
        block_on(check_standalone_repository(
            &site(),
            checks,
            solutions,
            hosts,
            request(&ana),
            NOW,
        ))
    }

    #[test]
    fn a_public_repository_that_is_no_solution_is_answered_and_kept_for_the_member() {
        let checks = InMemoryChecks::default();

        let checked = check(&checks, &InMemorySolutions::default(), &public());

        assert_eq!(checked, Ok(StandaloneCheck::New(repository())));
        let kept = checks.checks();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].member_id, ana().id());
        assert_eq!(kept[0].answer, Some(repository()));
    }

    #[test]
    fn what_the_host_answers_refuses_it_as_on_a_problems_page() {
        for (answer, refusal, kept) in [
            (
                HostAnswer::NoPublicRepository,
                CheckRefusal::NoPublicRepository,
                1,
            ),
            (
                HostAnswer::CouldNotAnswer,
                CheckRefusal::HostCouldNotAnswer,
                1,
            ),
            (HostAnswer::NotAsked, CheckRefusal::HostCouldNotAnswer, 0),
        ] {
            let checks = InMemoryChecks::default();

            let checked = check(
                &checks,
                &InMemorySolutions::default(),
                &FakeHosts::answering(answer),
            );

            assert_eq!(checked, Err(StandaloneCheckError::Refused(refusal)));
            assert_eq!(checks.checks().len(), kept, "{refusal:?}");
        }
    }

    #[test]
    fn a_solution_anyone_sees_is_named_even_at_every_cap_and_a_hidden_one_is_refused() {
        let at_every_cap = betos_solution()
            .with_removed_at(ana().id(), [NOW; 2])
            .with_logged_at(ana().id(), [NOW; 5]);
        let name = a_solution_by(beto().id(), NOW)
            .content
            .text
            .name()
            .to_owned();

        let seen = check(&InMemoryChecks::default(), &at_every_cap, &public());
        let hidden = check(
            &InMemoryChecks::default(),
            &betos_solution().all_hidden(),
            &public(),
        );

        assert_eq!(
            seen,
            Ok(StandaloneCheck::AlreadyASolution(NamedSolution {
                number: 1,
                name
            }))
        );
        assert_eq!(
            hidden,
            Err(StandaloneCheckError::Refused(CheckRefusal::Hidden))
        );
    }

    #[test]
    fn a_new_repository_is_refused_at_a_posting_cap_with_its_wait() {
        let solutions =
            InMemorySolutions::default().with_removed_at(ana().id(), [NOW - Duration::hours(2); 2]);

        let checked = check(&InMemoryChecks::default(), &solutions, &public());

        let reached = CapReached::FirstDay(Wait::Hours(22));
        assert_eq!(
            checked,
            Err(StandaloneCheckError::Refused(
                CheckRefusal::PostingCapReached(reached)
            ))
        );
    }

    /// Everything is wrong at first, and each step puts right what the one before was refused
    /// for, so each refusal wins over all that come after it.
    #[test]
    fn the_first_check_that_fails_answers_and_no_host_is_asked() {
        let ana = ana();
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let blocked = || site().with_block(&address("ana"), block);
        let consented = StandaloneCheckRequest {
            repository: "no",
            ..request(&ana)
        };
        let everything_wrong = StandaloneCheckRequest {
            consent_version: IN_FORCE + 1,
            ..consented
        };
        let refused = |refusal| Err(StandaloneCheckError::Refused(refusal));

        for (members, request, expected) in [
            (
                blocked(),
                everything_wrong,
                Err(StandaloneCheckError::ConsentNotCurrent),
            ),
            (blocked(), consented, Err(StandaloneCheckError::Blocked)),
            (
                site(),
                consented,
                refused(CheckRefusal::Address(InvalidRepositoryAddress)),
            ),
            (
                site(),
                request(&ana),
                refused(CheckRefusal::ChecksUsedUp(Wait::Hours(4))),
            ),
        ] {
            let checks =
                InMemoryChecks::default().with_checks_at(ana.id(), [NOW - Duration::hours(20); 20]);
            let hosts = public();

            let checked = block_on(check_standalone_repository(
                &members,
                &checks,
                &InMemorySolutions::default(),
                &hosts,
                request,
                NOW,
            ));

            assert_eq!(checked, expected);
            assert_eq!(hosts.asked(), [""; 0], "{expected:?}");
            assert_eq!(checks.checks().len(), 20, "{expected:?}");
        }
    }

    #[test]
    fn a_member_who_left_the_site_meanwhile_has_nothing_kept() {
        let gone = InMemoryChecks::default().without_member(ana().id());
        let leaving = InMemoryChecks::default();
        leaving.let_the_member_leave_meanwhile();

        for checks in [gone, leaving] {
            let checked = check(&checks, &InMemorySolutions::default(), &public());

            assert_eq!(checked, Err(StandaloneCheckError::NoMember));
            assert_eq!(checks.checks(), []);
        }
    }
}
