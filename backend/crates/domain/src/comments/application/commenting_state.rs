use time::OffsetDateTime;

use super::ports::CommentRepository;
use crate::comments::COMMENT_FORM_CAPS;
use crate::members::Member;
use crate::members::application::{MemberRepository, RepositoryError, may_write};
use crate::problems::CapReached;

/// Whether a **Member** may write a **Comment** now, as the thread asks before it shows the form
/// and each "Responder" (spec #480, "The limits").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentingState {
    /// One more **Comment** of theirs fits.
    Open,
    /// The **Member's** consent is to an older **Privacy notice**, which they must accept again
    /// first (ADR 0014).
    ConsentNotCurrent,
    /// The **Member** is **Blocked** (ADR 0020).
    Blocked,
    /// A cap of the whole site or the **Member's** daily one is reached, and the wait until one
    /// more fits (ADR 0019). It is never [`CapReached::PerMinute`].
    CapReached(CapReached),
}

/// Whether the **Member** `member` may write a **Comment** at `now`, so the thread tells them
/// before they write rather than after.
///
/// It asks what [`write_comment`](super::write_comment) asks, in the same order, leaving out what
/// needs the text or its place: a **Member** whose consent is not to the **Privacy notice** at
/// `consent_version`, the one in force, is [`CommentingState::ConsentNotCurrent`]; one who may not
/// write, as [`may_write`] answers, is [`CommentingState::Blocked`]; then the caps of
/// [`COMMENT_FORM_CAPS`] judge one more, which leave out the cap by the minute. The consent is asked
/// here because the page of a **Post** opens on an older one to whoever posted it, so that they reach
/// its "Eliminar". The check when it is sent stays the backstop.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed.
pub async fn commenting_state<M: MemberRepository, C: CommentRepository>(
    members: &M,
    comments: &C,
    member: &Member,
    consent_version: u32,
    now: OffsetDateTime,
) -> Result<CommentingState, RepositoryError> {
    if !member.consent_is_current(consent_version) {
        return Ok(CommentingState::ConsentNotCurrent);
    }
    if !may_write(members, member.id(), now).await? {
        return Ok(CommentingState::Blocked);
    }
    let caps = COMMENT_FORM_CAPS.in_force(member.consented_at(), now);
    let counted = comments
        .counted_comments(member.id(), caps.counted_after())
        .await?;
    Ok(match caps.judge(counted.stored()) {
        Ok(_) => CommentingState::Open,
        Err(reached) => CommentingState::CapReached(reached),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;
    use uuid::Uuid;

    use super::super::fakes::InMemoryComments;
    use super::super::ports::SentTo;
    use super::super::write_comment::{WriteCommentRequest, write_comment};
    use super::*;
    use crate::members::Block;
    use crate::members::application::fakes::{
        InMemoryMembers, InMemoryOperator, NOW, address, member,
    };
    use crate::problems::{PostNumber, Wait};
    use crate::reports::ReportReason;

    /// The version of the **Privacy notice** the fake Members consented to.
    const IN_FORCE: u32 = 1;
    const PROBLEM: PostNumber = PostNumber::problem(1);

    fn ana() -> Member {
        member(1, "ana")
    }

    fn site() -> InMemoryMembers {
        InMemoryMembers::default().with_login(&address("ana"), &ana())
    }

    /// Ana writes a **Comment** at each of `at`, all stored.
    fn ana_writes(comments: &InMemoryComments, at: impl IntoIterator<Item = OffsetDateTime>) {
        let ana = ana();
        for at in at {
            let text = format!("Escrito el {at}");
            let request = WriteCommentRequest {
                member: &ana,
                consent_version: IN_FORCE,
                id: Uuid::nil(),
                sent_to: SentTo::Post(PROBLEM),
                text: &text,
            };
            let operator = InMemoryOperator::default();
            block_on(write_comment(&site(), comments, &operator, request, at)).unwrap();
        }
    }

    fn state_of_ana(comments: &InMemoryComments, now: OffsetDateTime) -> CommentingState {
        block_on(commenting_state(&site(), comments, &ana(), IN_FORCE, now)).unwrap()
    }

    #[test]
    fn it_is_open_until_a_cap_by_the_day_is_reached_and_then_says_the_wait() {
        let comments = InMemoryComments::default().with_post(PROBLEM);
        ana_writes(&comments, (1..=9).map(|n| NOW + Duration::minutes(n)));
        let now = NOW + Duration::hours(2);
        assert_eq!(state_of_ana(&comments, now), CommentingState::Open);

        ana_writes(&comments, [now]);

        // The first day started at NOW and ends in 22 hours.
        assert_eq!(
            state_of_ana(&comments, now),
            CommentingState::CapReached(CapReached::FirstDay(Wait::Hours(22)))
        );
    }

    #[test]
    fn it_stays_open_when_only_the_cap_by_the_minute_is_reached() {
        let comments = InMemoryComments::default().with_post(PROBLEM);
        ana_writes(&comments, [NOW, NOW + Duration::seconds(1)]);

        let state = state_of_ana(&comments, NOW + Duration::seconds(2));

        assert_eq!(state, CommentingState::Open);
    }

    #[test]
    fn a_blocked_member_is_told_so() {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let members = site().with_block(&address("ana"), block);
        let comments = InMemoryComments::default();

        let state = block_on(commenting_state(&members, &comments, &ana(), IN_FORCE, NOW));

        assert_eq!(state, Ok(CommentingState::Blocked));
    }

    #[test]
    fn a_member_on_an_older_consent_is_told_so_before_a_block() {
        let block = Block::new(ReportReason::SpamOrAdvertising, None, NOW).unwrap();
        let members = site().with_block(&address("ana"), block);
        let comments = InMemoryComments::default();

        let state = block_on(commenting_state(
            &members,
            &comments,
            &ana(),
            IN_FORCE + 1,
            NOW,
        ));

        assert_eq!(state, Ok(CommentingState::ConsentNotCurrent));
    }

    #[test]
    fn a_storage_that_fails_answers_no_state() {
        let comments = InMemoryComments::default();
        comments.fail();

        let state = block_on(commenting_state(&site(), &comments, &ana(), IN_FORCE, NOW));

        assert_eq!(state, Err(RepositoryError));
    }
}
