use time::OffsetDateTime;

use super::ports::{MemberRepository, RepositoryError};
use crate::members::Member;

/// What the form on the re-consent page hands over, for the **Member** who is logged in.
///
/// The caller says which version of the **Privacy notice** is in force, so the use case
/// knows no constant of the API.
#[derive(Debug, Clone, Copy)]
pub struct ConsentRequest<'a> {
    /// The **Member** who posted the form, as they are stored.
    pub member: &'a Member,
    /// Whether the Member ticked the box accepting the **Privacy notice** in force.
    pub accepts_privacy_notice: bool,
    /// The version of the **Privacy notice** the Member was shown, the one in force, which
    /// their consent is to from now on.
    pub consent_version: u32,
}

/// What accepting the **Privacy notice** in force did. The **Member**'s consent is to that
/// version either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivacyNoticeAccepted {
    /// The version and the moment were recorded, in place of the consent the **Member** gave
    /// before.
    ConsentRecorded,
    /// The **Member**'s consent already was to the version in force: nothing was recorded,
    /// and the date they consented stays.
    NothingToAccept,
}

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

/// The **Member** of `request` accepts at `now` the **Privacy notice** in force, after a
/// material change to it made their consent an older one (ADR 0014).
///
/// What is recorded is the version and the moment, in place of the consent they gave before.
/// A **Member** whose consent already is to the version in force has nothing to accept, so
/// nothing is recorded and the date they consented stays: the form posted twice, or from a
/// page rendered before they accepted on another device, does not move it.
///
/// # Errors
///
/// [`AcceptPrivacyNoticeError::BoxNotTicked`] when the box is not ticked, whatever the
/// Member's consent is to; [`AcceptPrivacyNoticeError::Repository`] when storage failed.
pub async fn accept_privacy_notice<M: MemberRepository>(
    members: &M,
    request: ConsentRequest<'_>,
    now: OffsetDateTime,
) -> Result<PrivacyNoticeAccepted, AcceptPrivacyNoticeError> {
    if !request.accepts_privacy_notice {
        return Err(AcceptPrivacyNoticeError::BoxNotTicked);
    }
    if request.member.consent_is_current(request.consent_version) {
        return Ok(PrivacyNoticeAccepted::NothingToAccept);
    }
    members
        .record_consent(request.member.id(), request.consent_version, now)
        .await?;
    Ok(PrivacyNoticeAccepted::ConsentRecorded)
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

    /// What the re-consent page hands over when `member` ticks the box while version 2 of the
    /// **Privacy notice** is in force.
    fn form(member: &Member) -> ConsentRequest<'_> {
        ConsentRequest {
            member,
            accepts_privacy_notice: true,
            consent_version: 2,
        }
    }

    #[test]
    fn accepting_records_the_version_in_force_and_the_moment() {
        let members = site();
        let jose = member(1, "José");

        let accepted = block_on(accept_privacy_notice(&members, form(&jose), LATER));

        assert_eq!(accepted, Ok(PrivacyNoticeAccepted::ConsentRecorded));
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
            form(&member(1, "José")),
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
            ConsentRequest {
                accepts_privacy_notice: false,
                ..form(&member(1, "José"))
            },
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
            ConsentRequest {
                consent_version: 1,
                ..form(&member(1, "José"))
            },
            LATER,
        ));

        assert_eq!(accepted, Ok(PrivacyNoticeAccepted::NothingToAccept));
        assert_eq!(members.members(), [member(1, "José"), member(2, "bea")]);
    }

    #[test]
    fn an_unticked_box_is_refused_even_when_the_consent_is_current() {
        let members = site();

        let accepted = block_on(accept_privacy_notice(
            &members,
            ConsentRequest {
                accepts_privacy_notice: false,
                consent_version: 1,
                ..form(&member(1, "José"))
            },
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
            form(&member(1, "José")),
            LATER,
        ));

        assert_eq!(
            accepted,
            Err(AcceptPrivacyNoticeError::Repository(RepositoryError))
        );
    }
}
