use time::OffsetDateTime;

use super::ports::{MemberRepository, RepositoryError};
use crate::members::Member;

/// Why the **Privacy notice** in force was not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AcceptPrivacyNoticeError {
    /// The box that accepts the **Privacy notice** is not ticked: consent is an act of the
    /// **Member**, never assumed (ADR 0014).
    #[error("the box that accepts the Privacy notice is not ticked")]
    BoxNotTicked,
    /// Storage failed; the **Member**'s consent is as it was.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// `member` accepts at `now` the **Privacy notice** at `current_version`, the one in force,
/// after a material change to it made their consent an older one (ADR 0014).
///
/// What is recorded is the version and the moment, in place of the consent they gave before.
/// A **Member** whose consent already is to `current_version` has nothing to accept, so
/// nothing is recorded and the date they consented stays: the form posted twice, or from a
/// page rendered before they accepted on another device, does not move it.
///
/// Answers whether a consent was recorded: `false` for the Member who had nothing to accept.
///
/// # Errors
///
/// [`AcceptPrivacyNoticeError::BoxNotTicked`] when `accepts_privacy_notice` is false, whatever
/// the Member's consent is to; [`AcceptPrivacyNoticeError::Repository`] when storage failed.
pub async fn accept_privacy_notice<M: MemberRepository>(
    members: &M,
    member: &Member,
    accepts_privacy_notice: bool,
    current_version: u32,
    now: OffsetDateTime,
) -> Result<bool, AcceptPrivacyNoticeError> {
    if !accepts_privacy_notice {
        return Err(AcceptPrivacyNoticeError::BoxNotTicked);
    }
    if member.consent_is_current(current_version) {
        return Ok(false);
    }
    members
        .record_consent(member.id(), current_version, now)
        .await?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{InMemoryMembers, NOW, address, member};
    use super::*;

    const LATER: OffsetDateTime = NOW.saturating_add(Duration::days(40));

    /// The site with two **Members**, José and bea, who both consented to version 1 at
    /// [`NOW`].
    fn site() -> InMemoryMembers {
        InMemoryMembers::default()
            .with_login(&address("jose"), &member(1, "José"))
            .with_login(&address("bea"), &member(2, "bea"))
    }

    #[test]
    fn accepting_records_the_version_in_force_and_the_moment() {
        let members = site();
        let jose = member(1, "José");

        let accepted = block_on(accept_privacy_notice(&members, &jose, true, 2, LATER));

        assert_eq!(accepted, Ok(true));
        let [jose, _] = members.members().try_into().unwrap();
        assert_eq!(jose.consent_version(), 2);
        assert_eq!(jose.consented_at(), LATER);
        assert_eq!(jose.username().as_typed(), "José");
    }

    #[test]
    fn accepting_changes_no_other_members_consent() {
        let members = site();

        block_on(accept_privacy_notice(
            &members,
            &member(1, "José"),
            true,
            2,
            LATER,
        ))
        .unwrap();

        let [_, bea] = members.members().try_into().unwrap();
        assert_eq!(bea, member(2, "bea"));
    }

    #[test]
    fn an_unticked_box_is_refused_and_records_nothing() {
        let members = site();

        let accepted = block_on(accept_privacy_notice(
            &members,
            &member(1, "José"),
            false,
            2,
            LATER,
        ));

        assert_eq!(accepted, Err(AcceptPrivacyNoticeError::BoxNotTicked));
        assert_eq!(members.members(), [member(1, "José"), member(2, "bea")]);
    }

    #[test]
    fn a_member_whose_consent_is_current_keeps_the_date_they_consented() {
        let members = site();

        let accepted = block_on(accept_privacy_notice(
            &members,
            &member(1, "José"),
            true,
            1,
            LATER,
        ));

        assert_eq!(accepted, Ok(false));
        assert_eq!(members.members(), [member(1, "José"), member(2, "bea")]);
    }

    #[test]
    fn an_unticked_box_is_refused_even_when_the_consent_is_current() {
        let members = site();

        let accepted = block_on(accept_privacy_notice(
            &members,
            &member(1, "José"),
            false,
            1,
            LATER,
        ));

        assert_eq!(accepted, Err(AcceptPrivacyNoticeError::BoxNotTicked));
    }

    #[test]
    fn a_consent_that_cannot_be_recorded_is_an_error() {
        let members = site();
        members.fail();

        let accepted = block_on(accept_privacy_notice(
            &members,
            &member(1, "José"),
            true,
            2,
            LATER,
        ));

        assert_eq!(
            accepted,
            Err(AcceptPrivacyNoticeError::Repository(RepositoryError))
        );
    }
}
