use time::OffsetDateTime;

use super::ports::{
    LoginAttemptRepository, MemberCreation, MemberRepository, RepositoryError, SessionRepository,
};
use super::start_session::start_session;
use crate::members::{
    LoginAttemptTokenHash, LoginDestination, Member, MemberId, Session, SessionTokenHash, Username,
    UsernameError,
};

/// What the form on the **Username** page hands over, for the browser's **Pending login**.
///
/// The caller issues the id of the **Member** this may create and the token of the session it
/// starts, and says which version of the **Privacy notice** is in force, so the use case
/// draws nothing at random and knows no constant of the API.
#[derive(Debug, Clone, Copy)]
pub struct MembershipRequest<'a> {
    /// The key of the browser's **Pending login**: the hash of the token its cookie carries.
    pub pending_login: LoginAttemptTokenHash,
    /// The **Username** as the person typed it.
    pub typed_username: &'a str,
    /// Whether the person ticked the box declaring they are 15 or older.
    pub is_15_or_older: bool,
    /// Whether the person ticked the box accepting the **Privacy notice**.
    pub accepts_privacy_notice: bool,
    /// The version of the **Privacy notice** the person was shown, which their consent is to.
    pub consent_version: u32,
    /// The id the new **Member** gets.
    pub member_id: MemberId,
    /// The key of the session to start: the hash of a fresh token.
    pub session_token_hash: SessionTokenHash,
}

/// Who the person behind a **Pending login** is from now on. They are logged in either way,
/// and the **Pending login** is gone. Each carries where the **Pending login** said to return
/// them to, or `None` for the home page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BecameMember {
    /// A new **Member**, with the **Username** they typed and their consent recorded.
    New {
        /// The new **Member**.
        member_id: MemberId,
        /// Where to return them to.
        destination: Option<LoginDestination>,
    },
    /// The **Member** their address already was the **Login** of: another browser finished
    /// first. What they typed and ticked here was ignored.
    Existing {
        /// That **Member**.
        member_id: MemberId,
        /// Where to return them to.
        destination: Option<LoginDestination>,
    },
}

/// Why nobody became a **Member**. Nothing was stored, and the **Pending login** is as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BecomeMemberError {
    /// The browser has no **Pending login**: it never proved an address, it proved one more
    /// than an hour ago, or it pressed "Cancelar".
    #[error("there is no Pending login to turn into a Member")]
    NoPendingLogin,
    /// The **Username** breaks a rule, or is not available: reserved, offensive, a
    /// **Member**'s or retired, which all read as [`UsernameError::NotAvailable`].
    #[error(transparent)]
    Username(#[from] UsernameError),
    /// One of the two boxes is not ticked, so the person did not consent (ADR 0014).
    #[error("both boxes must be ticked to become a Member")]
    BoxesNotTicked,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Turns a **Pending login** into a **Member** at `now`: the person picked a **Username**,
/// declared they are 15 or older and accepted the **Privacy notice** (ADR 0014).
///
/// The **Member**, their **Login**, their consent and its version, and their session are
/// stored together, with the **Pending login** deleted, or nothing is. There is no
/// **Member** before this, and nothing was reserved while the **Pending login** waited.
///
/// When the address already is a **Member**'s **Login**, because another browser with a
/// **Pending login** for it finished first, the typed name and the boxes are ignored: the
/// **Pending login** is discarded and a session starts for that **Member** (ADR 0012).
///
/// # Errors
///
/// [`BecomeMemberError`] says why nobody became a **Member**. The rules of the **Username**
/// are judged before the boxes, and the boxes before storage is asked whether the name is
/// free, so a person who did not consent learns nothing about who is a **Member**.
pub async fn become_member<A, M, S>(
    attempts: &A,
    members: &M,
    sessions: &S,
    request: MembershipRequest<'_>,
    now: OffsetDateTime,
) -> Result<BecameMember, BecomeMemberError>
where
    A: LoginAttemptRepository,
    M: MemberRepository,
    S: SessionRepository,
{
    let pending_login = attempts
        .find(request.pending_login)
        .await?
        .filter(|attempt| attempt.is_pending_login(now))
        .ok_or(BecomeMemberError::NoPendingLogin)?;
    let address = pending_login.address();
    let destination = pending_login.destination();
    if let Some(existing) = members.find_by_email_login(address).await? {
        return log_in_existing(attempts, sessions, &request, existing, now)
            .await
            .map(|member_id| BecameMember::Existing {
                member_id,
                destination,
            });
    }

    let username = Username::new(request.typed_username)?;
    if !(request.is_15_or_older && request.accepts_privacy_notice) {
        return Err(BecomeMemberError::BoxesNotTicked);
    }
    let member = Member::new(request.member_id, username, request.consent_version, now);
    let session = Session::start(request.session_token_hash, member.id(), now);
    let creation = members
        .create(&member, address, &session, request.pending_login)
        .await?;
    match creation {
        MemberCreation::Created => Ok(BecameMember::New {
            member_id: member.id(),
            destination,
        }),
        MemberCreation::NoPendingLogin => Err(BecomeMemberError::NoPendingLogin),
        // Storage refuses a taken Username and a taken Login alike, and two browsers that
        // race with the same Username are refused for the Username. So the Login is looked up
        // again: taken a moment ago, the other browser finished first, which logs this one
        // in; still free, it was the Username.
        MemberCreation::Refused => match members.find_by_email_login(address).await? {
            Some(existing) => log_in_existing(attempts, sessions, &request, existing, now)
                .await
                .map(|member_id| BecameMember::Existing {
                    member_id,
                    destination,
                }),
            None => Err(UsernameError::NotAvailable.into()),
        },
    }
}

/// Discards the **Pending login** and logs the browser in as `existing`, the **Member** its
/// address already belongs to.
async fn log_in_existing<A: LoginAttemptRepository, S: SessionRepository>(
    attempts: &A,
    sessions: &S,
    request: &MembershipRequest<'_>,
    existing: MemberId,
    now: OffsetDateTime,
) -> Result<MemberId, BecomeMemberError> {
    attempts.void(request.pending_login).await?;
    start_session(sessions, request.session_token_hash, existing, now).await?;
    Ok(existing)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;
    use uuid::Uuid;

    use super::super::fakes::{
        InMemoryLoginAttempts, InMemoryMembers, InMemorySessions, NOW, address, attempt_key, key,
        member, pending_login,
    };
    use super::*;
    use crate::members::LoginAttempt;

    const NEW_ID: MemberId = MemberId::new(Uuid::from_u128(7));

    /// The site with ana's address proven at [`NOW`] in the browser whose **Pending login**
    /// is `attempt_key(1)`. Nobody is a **Member** yet.
    struct Site {
        attempts: InMemoryLoginAttempts,
        members: InMemoryMembers,
        sessions: InMemorySessions,
    }

    impl Site {
        fn with_a_pending_login_for_ana() -> Self {
            Self {
                attempts: InMemoryLoginAttempts::default()
                    .with_attempt(pending_login(1, "ana", NOW)),
                members: InMemoryMembers::default(),
                sessions: InMemorySessions::default(),
            }
        }

        fn with_members(self, members: InMemoryMembers) -> Self {
            Self { members, ..self }
        }

        /// The browser submits `request`, `after` its address was proven.
        fn submit(
            &self,
            request: MembershipRequest<'_>,
            after: Duration,
        ) -> Result<BecameMember, BecomeMemberError> {
            block_on(become_member(
                &self.attempts,
                &self.members,
                &self.sessions,
                request,
                NOW + after,
            ))
        }

        /// The browser submits the form with `typed_username` and both boxes ticked.
        fn pick(&self, typed_username: &str) -> Result<BecameMember, BecomeMemberError> {
            self.submit(form(typed_username), Duration::ZERO)
        }

        fn nothing_was_stored(&self) -> bool {
            self.members.sessions().is_empty()
                && self.members.deleted_pending_logins().is_empty()
                && self.sessions.keys().is_empty()
                && self.attempts.keys() == [attempt_key(1)]
        }
    }

    /// The form of the browser whose **Pending login** is `attempt_key(1)`, with both boxes
    /// ticked.
    fn form(typed_username: &str) -> MembershipRequest<'_> {
        MembershipRequest {
            pending_login: attempt_key(1),
            typed_username,
            is_15_or_older: true,
            accepts_privacy_notice: true,
            consent_version: 3,
            member_id: NEW_ID,
            session_token_hash: key(1),
        }
    }

    /// What becoming a new **Member** answers when the **Pending login** has no destination.
    const fn new_member(member_id: MemberId) -> BecameMember {
        BecameMember::New {
            member_id,
            destination: None,
        }
    }

    /// What logging in as an existing **Member** answers when the **Pending login** has no
    /// destination.
    const fn existing_member(member_id: MemberId) -> BecameMember {
        BecameMember::Existing {
            member_id,
            destination: None,
        }
    }

    /// ana's **Pending login** of [`Site::with_a_pending_login_for_ana`], on the way to the
    /// posting form.
    fn on_the_way_to_the_posting_form() -> InMemoryLoginAttempts {
        let held = pending_login(1, "ana", NOW).leading_to(Some(LoginDestination::PostingForm));
        InMemoryLoginAttempts::default().with_attempt(held)
    }

    #[test]
    fn a_new_member_is_returned_to_where_the_pending_login_was_leading() {
        let site = Site {
            attempts: on_the_way_to_the_posting_form(),
            ..Site::with_a_pending_login_for_ana()
        };

        let became = site.pick("ana");

        assert_eq!(
            became,
            Ok(BecameMember::New {
                member_id: NEW_ID,
                destination: Some(LoginDestination::PostingForm),
            })
        );
    }

    #[test]
    fn a_member_another_browser_made_first_is_returned_to_where_this_one_was_leading() {
        let site = Site {
            attempts: on_the_way_to_the_posting_form(),
            ..after_the_other_browser_finished_first()
        };

        let became = site.pick("ana");

        assert_eq!(
            became,
            Ok(BecameMember::Existing {
                member_id: member(1, "Ana").id(),
                destination: Some(LoginDestination::PostingForm),
            })
        );
    }

    #[test]
    fn a_person_who_picks_a_username_and_ticks_both_boxes_becomes_a_member() {
        let site = Site::with_a_pending_login_for_ana();

        let became = site.submit(form("Ana_María"), Duration::minutes(5));

        assert_eq!(became, Ok(new_member(NEW_ID)));
        let [ana] = site.members.members().try_into().unwrap();
        assert_eq!(ana.id(), NEW_ID);
        assert_eq!(ana.username().as_typed(), "Ana_María");
        let login = block_on(site.members.find_by_email_login(&address("ana")));
        assert_eq!(login, Ok(Some(NEW_ID)));
    }

    #[test]
    fn the_consent_is_recorded_at_that_moment_with_the_version_consented_to() {
        let site = Site::with_a_pending_login_for_ana();

        site.submit(form("ana"), Duration::minutes(5)).unwrap();

        let [ana] = site.members.members().try_into().unwrap();
        assert_eq!(ana.consented_at(), NOW + Duration::minutes(5));
        assert_eq!(ana.consent_version(), 3);
    }

    #[test]
    fn the_new_member_is_logged_in_and_their_pending_login_is_deleted_with_it() {
        let site = Site::with_a_pending_login_for_ana();

        site.submit(form("ana"), Duration::minutes(5)).unwrap();

        let [session] = site.members.sessions().try_into().unwrap();
        assert_eq!(session.token_hash(), key(1));
        assert_eq!(session.member_id(), NEW_ID);
        assert_eq!(session.created_at(), NOW + Duration::minutes(5));
        assert_eq!(site.members.deleted_pending_logins(), [attempt_key(1)]);
    }

    #[test]
    fn nobody_becomes_a_member_without_declaring_they_are_15_or_older() {
        let site = Site::with_a_pending_login_for_ana();
        let request = MembershipRequest {
            is_15_or_older: false,
            ..form("ana")
        };

        let became = site.submit(request, Duration::ZERO);

        assert_eq!(became, Err(BecomeMemberError::BoxesNotTicked));
        assert!(site.members.members().is_empty());
        assert!(site.nothing_was_stored());
    }

    #[test]
    fn nobody_becomes_a_member_without_accepting_the_privacy_notice() {
        let site = Site::with_a_pending_login_for_ana();
        let request = MembershipRequest {
            accepts_privacy_notice: false,
            ..form("ana")
        };

        let became = site.submit(request, Duration::ZERO);

        assert_eq!(became, Err(BecomeMemberError::BoxesNotTicked));
        assert!(site.members.members().is_empty());
        assert!(site.nothing_was_stored());
    }

    #[test]
    fn a_username_that_breaks_a_rule_is_refused_naming_the_rule() {
        let site = Site::with_a_pending_login_for_ana();

        let became = site.pick("an");

        assert_eq!(became, Err(UsernameError::TooShort.into()));
        assert!(site.members.members().is_empty());
        assert!(site.nothing_was_stored());
    }

    #[test]
    fn a_reserved_username_is_not_available() {
        let site = Site::with_a_pending_login_for_ana();

        assert_eq!(site.pick("Admin"), Err(UsernameError::NotAvailable.into()));
        assert!(site.nothing_was_stored());
    }

    #[test]
    fn a_username_that_differs_from_a_members_only_in_capitals_and_accents_is_not_available() {
        let jose = InMemoryMembers::default().with_login(&address("jose"), &member(1, "José"));
        let site = Site::with_a_pending_login_for_ana().with_members(jose);

        let became = site.pick("JOSE");

        assert_eq!(became, Err(UsernameError::NotAvailable.into()));
        assert_eq!(site.members.members(), [member(1, "José")]);
        assert!(site.nothing_was_stored());
    }

    #[test]
    fn the_username_of_a_member_who_left_is_not_available() {
        let members = InMemoryMembers::default().with_retired_username("pena");
        let site = Site::with_a_pending_login_for_ana().with_members(members);

        let became = site.pick("Peña");

        assert_eq!(became, Err(UsernameError::NotAvailable.into()));
        assert!(site.nothing_was_stored());
    }

    #[test]
    fn a_broken_rule_is_named_even_when_the_boxes_are_not_ticked() {
        let site = Site::with_a_pending_login_for_ana();
        let request = MembershipRequest {
            is_15_or_older: false,
            accepts_privacy_notice: false,
            ..form("9ana")
        };

        let became = site.submit(request, Duration::ZERO);

        assert_eq!(became, Err(UsernameError::DoesNotStartWithLetter.into()));
    }

    #[test]
    fn a_person_who_did_not_tick_the_boxes_is_not_told_whether_a_username_is_taken() {
        let jose = InMemoryMembers::default().with_login(&address("jose"), &member(1, "José"));
        let site = Site::with_a_pending_login_for_ana().with_members(jose);
        let request = MembershipRequest {
            accepts_privacy_notice: false,
            ..form("jose")
        };

        let became = site.submit(request, Duration::ZERO);

        assert_eq!(became, Err(BecomeMemberError::BoxesNotTicked));
    }

    #[test]
    fn a_browser_with_no_pending_login_cannot_become_a_member() {
        let site = Site::with_a_pending_login_for_ana();
        let request = MembershipRequest {
            pending_login: attempt_key(2),
            ..form("ana")
        };

        let became = site.submit(request, Duration::ZERO);

        assert_eq!(became, Err(BecomeMemberError::NoPendingLogin));
        assert!(site.members.members().is_empty());
    }

    #[test]
    fn an_attempt_whose_code_was_never_verified_is_not_a_pending_login() {
        let unverified = LoginAttempt::start(
            attempt_key(1),
            address("ana"),
            super::super::fakes::code_hash(1),
            NOW,
        );
        let site = Site {
            attempts: InMemoryLoginAttempts::default().with_attempt(unverified),
            ..Site::with_a_pending_login_for_ana()
        };

        assert_eq!(site.pick("ana"), Err(BecomeMemberError::NoPendingLogin));
        assert!(site.members.members().is_empty());
    }

    #[test]
    fn a_pending_login_works_until_its_hour_has_passed_and_not_after() {
        let just_in_time = Site::with_a_pending_login_for_ana();
        let too_late = Site::with_a_pending_login_for_ana();

        let became = just_in_time.submit(form("ana"), Duration::hours(1) - Duration::SECOND);
        let refused = too_late.submit(form("ana"), Duration::hours(1));

        assert_eq!(became, Ok(new_member(NEW_ID)));
        assert_eq!(refused, Err(BecomeMemberError::NoPendingLogin));
        assert!(too_late.members.members().is_empty());
        assert!(too_late.nothing_was_stored());
    }

    /// The site where ana's address was proven in two browsers and the other one, whose
    /// **Pending login** was `attempt_key(2)`, already made her the **Member** `Ana`.
    fn after_the_other_browser_finished_first() -> Site {
        let ana = InMemoryMembers::default().with_login(&address("ana"), &member(1, "Ana"));
        Site::with_a_pending_login_for_ana().with_members(ana)
    }

    #[test]
    fn a_second_browser_is_logged_in_as_the_member_the_first_one_created() {
        let site = after_the_other_browser_finished_first();

        let became = site.pick("otro_nombre");

        let ana = member(1, "Ana").id();
        assert_eq!(became, Ok(existing_member(ana)));
        assert_eq!(site.members.members(), [member(1, "Ana")]);
        let session = site.sessions.session(key(1)).unwrap();
        assert_eq!(session.member_id(), ana);
        assert_eq!(site.attempts.keys(), []);
    }

    #[test]
    fn a_second_browser_is_logged_in_whatever_it_typed_and_ticked() {
        let site = after_the_other_browser_finished_first();
        let request = MembershipRequest {
            is_15_or_older: false,
            accepts_privacy_notice: false,
            ..form("no vale")
        };

        let became = site.submit(request, Duration::ZERO);

        assert_eq!(became, Ok(existing_member(member(1, "Ana").id())));
    }

    #[test]
    fn a_second_browser_whose_pending_login_is_older_than_an_hour_is_not_logged_in() {
        let site = after_the_other_browser_finished_first();

        let became = site.submit(form("ana"), Duration::hours(1));

        assert_eq!(became, Err(BecomeMemberError::NoPendingLogin));
        assert_eq!(site.sessions.keys(), []);
    }

    #[test]
    fn a_browser_that_loses_the_race_while_it_submits_is_logged_in_as_the_winners_member() {
        let site = Site::with_a_pending_login_for_ana();
        site.members
            .let_another_browser_finish_first(&address("ana"), &member(1, "Ana"));

        let became = site.pick("ana");

        let ana = member(1, "Ana").id();
        assert_eq!(became, Ok(existing_member(ana)));
        assert_eq!(site.members.members(), [member(1, "Ana")]);
        assert_eq!(site.sessions.session(key(1)).unwrap().member_id(), ana);
        assert_eq!(site.attempts.keys(), []);
    }

    #[test]
    fn a_pending_login_cancelled_while_it_is_submitted_makes_nobody_a_member() {
        let site = Site::with_a_pending_login_for_ana();
        site.members.lose_the_pending_login();

        let became = site.pick("ana");

        assert_eq!(became, Err(BecomeMemberError::NoPendingLogin));
        assert!(site.members.members().is_empty());
        assert!(site.members.sessions().is_empty());
        assert_eq!(site.sessions.keys(), []);
    }

    #[test]
    fn attempts_that_fail_are_an_error_and_nobody_becomes_a_member() {
        let site = Site::with_a_pending_login_for_ana();
        site.attempts.fail();

        assert_eq!(site.pick("ana"), Err(RepositoryError.into()));
        assert!(site.members.members().is_empty());
    }

    #[test]
    fn members_that_cannot_be_read_are_an_error() {
        let site = Site::with_a_pending_login_for_ana();
        site.members.fail();

        assert_eq!(site.pick("ana"), Err(RepositoryError.into()));
    }

    #[test]
    fn a_member_that_cannot_be_stored_is_an_error_and_the_pending_login_is_kept() {
        let site = Site::with_a_pending_login_for_ana();
        site.members.fail_to_create();

        assert_eq!(site.pick("ana"), Err(RepositoryError.into()));
        assert!(site.members.members().is_empty());
        assert!(site.nothing_was_stored());
    }

    #[test]
    fn a_session_that_cannot_be_started_for_the_existing_member_is_an_error() {
        let site = after_the_other_browser_finished_first();
        site.sessions.fail();

        assert_eq!(site.pick("ana"), Err(RepositoryError.into()));
    }
}
