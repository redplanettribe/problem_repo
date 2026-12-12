use time::OffsetDateTime;

use super::ports::{LoginAttemptRepository, MemberRepository, RepositoryError, SessionRepository};
use super::start_session::start_session;
use crate::members::{
    LoginAttempt, LoginAttemptTokenHash, LoginCodeHash, LoginDestination, MemberId,
    SessionTokenHash,
};

/// What a browser hands over to log in: the **Login code** a person typed, for its own login
/// attempt.
///
/// The caller hashes the typed code as the code that was sent was hashed, and issues the token
/// of the session a correct code starts, so the use case draws nothing at random and hashes
/// nothing.
#[derive(Debug, Clone, Copy)]
pub struct CodeCheck {
    /// The key of the browser's login attempt: the hash of the token its cookie carries.
    pub attempt_token_hash: LoginAttemptTokenHash,
    /// What would be stored of the typed code, were it the attempt's.
    pub typed_code: LoginCodeHash,
    /// The key of the session to start when the code is right and the address has a
    /// **Member**: the hash of a fresh token.
    pub session_token_hash: SessionTokenHash,
}

/// What became of a typed **Login code**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeChecked {
    /// The code is right and its address is the **Login** of this **Member**, who now has a
    /// session. The attempt is gone, so the code cannot be used again.
    LoggedIn {
        /// The **Member** who is logged in.
        member_id: MemberId,
        /// Where the attempt said to return them to, or `None` for the home page.
        destination: Option<LoginDestination>,
    },
    /// The code is right, and its address is no **Member**'s **Login**. No session started:
    /// the attempt is held as a **Pending login** until the person picks a **Username** and
    /// consents, for an hour at most. Typing a code again while it is held answers the same.
    PendingLogin,
    /// The code is not the one that was sent. It may be typed `tries_left` more times, at
    /// least once.
    Wrong {
        /// How many more times a code may be typed.
        tries_left: u32,
    },
    /// The code no longer works, right or wrong: its 10 minutes passed, its tries ran out, or
    /// it was already used. Only a new code helps.
    Void,
    /// No login attempt has the key the browser gave: its code was used, or ran out and was
    /// cleaned up, or the key was never one. Nothing is taken from any attempt, and only a new
    /// code helps (ADR 0015).
    NoAttempt,
}

/// Checks the **Login code** a person typed at `now` and, when it is the one sent to the
/// **Login** of a **Member**, logs that Member in (ADR 0012).
///
/// Every check takes one of the attempt's 5 tries before the code is looked at, so checks
/// made at once cannot try more codes than there are tries. A right code is used up by
/// deleting its attempt, and only the check that deletes it starts a session.
///
/// A right code for an address with no **Member** turns the attempt into a **Pending login**,
/// held for an hour from `now` with nothing reserved and nobody logged in.
///
/// # Errors
///
/// [`RepositoryError`] when storage failed. A try may have been taken, and a right code may
/// be used up with nobody logged in, in which case the person asks for a new one.
pub async fn log_in_with_code<A, M, S>(
    attempts: &A,
    members: &M,
    sessions: &S,
    check: CodeCheck,
    now: OffsetDateTime,
) -> Result<CodeChecked, RepositoryError>
where
    A: LoginAttemptRepository,
    M: MemberRepository,
    S: SessionRepository,
{
    let Some(attempt) = attempts.find(check.attempt_token_hash).await? else {
        return Ok(CodeChecked::NoAttempt);
    };
    if attempt.is_pending_login(now) {
        return Ok(CodeChecked::PendingLogin);
    }
    if !attempt.code_can_be_tried(now) {
        return Ok(CodeChecked::Void);
    }
    let Some(tries_left) = attempts.spend_try(check.attempt_token_hash).await? else {
        return Ok(CodeChecked::Void);
    };
    if !attempt.code_is(check.typed_code) {
        return Ok(match tries_left {
            0 => CodeChecked::Void,
            tries_left => CodeChecked::Wrong { tries_left },
        });
    }
    let Some(member_id) = members.find_by_email_login(attempt.address()).await? else {
        let held = attempts
            .hold_as_pending_login(check.attempt_token_hash, now, LoginAttempt::hold_ends(now))
            .await?;
        return Ok(if held {
            CodeChecked::PendingLogin
        } else {
            CodeChecked::Void
        });
    };
    if attempts.void(check.attempt_token_hash).await?.is_none() {
        return Ok(CodeChecked::Void);
    }
    start_session(sessions, check.session_token_hash, member_id, now).await?;
    Ok(CodeChecked::LoggedIn {
        member_id,
        destination: attempt.destination(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;
    use time::Duration;

    use super::super::fakes::{
        InMemoryLoginAttempts, InMemoryMembers, InMemorySessions, NOW, address, attempt_key, key,
        member,
    };
    use super::*;

    const RIGHT: LoginCodeHash = LoginCodeHash::new([1; 32]);
    const WRONG: LoginCodeHash = LoginCodeHash::new([2; 32]);

    /// The site with a code sent to ana's address at [`NOW`], for the browser whose attempt is
    /// `attempt_key(1)`. ana is a **Member**.
    struct Site {
        attempts: InMemoryLoginAttempts,
        members: InMemoryMembers,
        sessions: InMemorySessions,
    }

    impl Site {
        fn with_a_code_sent_to_ana() -> Self {
            let attempt = LoginAttempt::start(attempt_key(1), address("ana"), RIGHT, NOW);
            Self {
                attempts: InMemoryLoginAttempts::default().with_attempt(attempt),
                members: InMemoryMembers::default().with_login(&address("ana"), &member(1, "ana")),
                sessions: InMemorySessions::default(),
            }
        }

        fn with_a_code_sent_to_nobody_yet() -> Self {
            Self {
                members: InMemoryMembers::default(),
                ..Self::with_a_code_sent_to_ana()
            }
        }

        /// The browser types `typed_code`, `after` the code was sent.
        fn check(
            &self,
            typed_code: LoginCodeHash,
            after: Duration,
        ) -> Result<CodeChecked, RepositoryError> {
            self.check_from(attempt_key(1), typed_code, after)
        }

        fn check_from(
            &self,
            attempt: LoginAttemptTokenHash,
            typed_code: LoginCodeHash,
            after: Duration,
        ) -> Result<CodeChecked, RepositoryError> {
            let check = CodeCheck {
                attempt_token_hash: attempt,
                typed_code,
                session_token_hash: key(1),
            };
            block_on(log_in_with_code(
                &self.attempts,
                &self.members,
                &self.sessions,
                check,
                NOW + after,
            ))
        }

        fn with_a_code_sent_to_ana_on_the_way_to(destination: LoginDestination) -> Self {
            let attempt = LoginAttempt::start(attempt_key(1), address("ana"), RIGHT, NOW)
                .leading_to(Some(destination));
            Self {
                attempts: InMemoryLoginAttempts::default().with_attempt(attempt),
                ..Self::with_a_code_sent_to_ana()
            }
        }

        fn tries_left(&self) -> u32 {
            self.attempts.attempt(attempt_key(1)).unwrap().tries_left()
        }
    }

    /// What a right code answers for `member_id` when the attempt has no destination.
    const fn logged_in_as(member_id: MemberId) -> CodeChecked {
        CodeChecked::LoggedIn {
            member_id,
            destination: None,
        }
    }

    #[test]
    fn the_right_code_logs_the_member_in_and_uses_the_code_up() {
        let site = Site::with_a_code_sent_to_ana();

        let checked = site.check(RIGHT, Duration::minutes(1)).unwrap();

        let ana = member(1, "ana").id();
        assert_eq!(checked, logged_in_as(ana));
        let session = site.sessions.session(key(1)).unwrap();
        assert_eq!(session.member_id(), ana);
        assert_eq!(session.created_at(), NOW + Duration::minutes(1));
        assert_eq!(site.attempts.keys(), []);
    }

    #[test]
    fn the_member_is_returned_to_where_the_attempt_was_leading() {
        let site = Site::with_a_code_sent_to_ana_on_the_way_to(LoginDestination::PostingForm);

        let checked = site.check(RIGHT, Duration::ZERO).unwrap();

        assert_eq!(
            checked,
            CodeChecked::LoggedIn {
                member_id: member(1, "ana").id(),
                destination: Some(LoginDestination::PostingForm),
            }
        );
    }

    #[test]
    fn a_pending_login_keeps_where_the_attempt_was_leading() {
        let site = Site {
            members: InMemoryMembers::default(),
            ..Site::with_a_code_sent_to_ana_on_the_way_to(LoginDestination::PostingForm)
        };

        site.check(RIGHT, Duration::ZERO).unwrap();

        let held = site.attempts.attempt(attempt_key(1)).unwrap();
        assert_eq!(held.destination(), Some(LoginDestination::PostingForm));
    }

    #[test]
    fn a_code_is_accepted_once() {
        let site = Site::with_a_code_sent_to_ana();
        site.check(RIGHT, Duration::ZERO).unwrap();

        let again = site.check(RIGHT, Duration::ZERO).unwrap();

        assert_eq!(again, CodeChecked::NoAttempt);
        assert_eq!(site.sessions.keys(), [key(1)]);
    }

    #[test]
    fn a_wrong_code_takes_a_try_and_logs_nobody_in() {
        let site = Site::with_a_code_sent_to_ana();

        let checked = site.check(WRONG, Duration::ZERO).unwrap();

        assert_eq!(checked, CodeChecked::Wrong { tries_left: 4 });
        assert_eq!(site.tries_left(), 4);
        assert_eq!(site.sessions.keys(), []);
    }

    #[test]
    fn the_right_code_is_accepted_after_4_wrong_ones() {
        let site = Site::with_a_code_sent_to_ana();
        for tries_left in [4, 3, 2, 1] {
            let wrong = site.check(WRONG, Duration::ZERO).unwrap();
            assert_eq!(wrong, CodeChecked::Wrong { tries_left });
        }

        let checked = site.check(RIGHT, Duration::ZERO).unwrap();

        assert_eq!(checked, logged_in_as(member(1, "ana").id()));
    }

    #[test]
    fn the_fifth_wrong_code_voids_the_code() {
        let site = Site::with_a_code_sent_to_ana();
        for _ in 0..4 {
            site.check(WRONG, Duration::ZERO).unwrap();
        }

        let fifth = site.check(WRONG, Duration::ZERO).unwrap();

        assert_eq!(fifth, CodeChecked::Void);
    }

    #[test]
    fn a_sixth_try_is_refused_even_with_the_right_code() {
        let site = Site::with_a_code_sent_to_ana();
        for _ in 0..5 {
            site.check(WRONG, Duration::ZERO).unwrap();
        }

        let sixth = site.check(RIGHT, Duration::ZERO).unwrap();

        assert_eq!(sixth, CodeChecked::Void);
        assert_eq!(site.sessions.keys(), []);
    }

    #[test]
    fn the_right_code_is_accepted_just_before_its_10_minutes_pass() {
        let site = Site::with_a_code_sent_to_ana();

        let checked = site.check(RIGHT, Duration::minutes(10) - Duration::SECOND);

        assert_eq!(checked, Ok(logged_in_as(member(1, "ana").id())));
    }

    #[test]
    fn the_right_code_is_refused_once_its_10_minutes_have_passed_and_no_try_is_taken() {
        let site = Site::with_a_code_sent_to_ana();

        let checked = site.check(RIGHT, Duration::minutes(10)).unwrap();

        assert_eq!(checked, CodeChecked::Void);
        assert_eq!(site.tries_left(), 5);
        assert_eq!(site.sessions.keys(), []);
    }

    #[test]
    fn the_right_code_from_a_browser_that_did_not_ask_for_it_is_refused_and_takes_no_try() {
        let site = Site::with_a_code_sent_to_ana();

        let checked = site
            .check_from(attempt_key(2), RIGHT, Duration::ZERO)
            .unwrap();

        assert_eq!(checked, CodeChecked::NoAttempt);
        assert_eq!(site.tries_left(), 5);
        assert_eq!(site.sessions.keys(), []);
    }

    #[test]
    fn the_right_code_for_an_address_with_no_member_starts_no_session() {
        let site = Site::with_a_code_sent_to_nobody_yet();

        let checked = site.check(RIGHT, Duration::ZERO).unwrap();

        assert_eq!(checked, CodeChecked::PendingLogin);
        assert_eq!(site.sessions.keys(), []);
        assert_eq!(site.attempts.keys(), [attempt_key(1)]);
    }

    #[test]
    fn the_right_code_for_an_address_with_no_member_is_held_as_a_pending_login_for_an_hour() {
        let site = Site::with_a_code_sent_to_nobody_yet();
        let verified_at = NOW + Duration::minutes(3);

        site.check(RIGHT, Duration::minutes(3)).unwrap();

        let attempt = site.attempts.attempt(attempt_key(1)).unwrap();
        assert_eq!(
            attempt.hold_expires_at(),
            Some(verified_at + Duration::hours(1))
        );
        assert!(attempt.is_pending_login(verified_at));
    }

    #[test]
    fn a_code_typed_again_while_the_pending_login_is_held_takes_no_try_and_extends_nothing() {
        let site = Site::with_a_code_sent_to_nobody_yet();
        site.check(RIGHT, Duration::ZERO).unwrap();
        let held = site.attempts.attempt(attempt_key(1)).unwrap();

        let again = site.check(WRONG, Duration::minutes(59)).unwrap();

        assert_eq!(again, CodeChecked::PendingLogin);
        assert_eq!(site.attempts.attempt(attempt_key(1)).unwrap(), held);
    }

    #[test]
    fn the_code_of_a_pending_login_whose_hour_passed_is_void() {
        let site = Site::with_a_code_sent_to_nobody_yet();
        site.check(RIGHT, Duration::ZERO).unwrap();

        let later = site.check(RIGHT, Duration::hours(1)).unwrap();

        assert_eq!(later, CodeChecked::Void);
        assert_eq!(site.sessions.keys(), []);
    }

    #[test]
    fn a_wrong_code_answers_the_same_whether_or_not_the_address_has_a_member() {
        let member = Site::with_a_code_sent_to_ana();
        let nobody = Site::with_a_code_sent_to_nobody_yet();

        assert_eq!(
            member.check(WRONG, Duration::ZERO),
            nobody.check(WRONG, Duration::ZERO)
        );
    }

    #[test]
    fn attempts_that_fail_are_an_error_and_nobody_is_logged_in() {
        let site = Site::with_a_code_sent_to_ana();
        site.attempts.fail();

        let checked = site.check(RIGHT, Duration::ZERO);

        assert_eq!(checked, Err(RepositoryError));
        assert_eq!(site.sessions.keys(), []);
    }

    #[test]
    fn members_that_fail_are_an_error_and_the_code_is_not_used_up() {
        let site = Site::with_a_code_sent_to_ana();
        site.members.fail();

        let checked = site.check(RIGHT, Duration::ZERO);

        assert_eq!(checked, Err(RepositoryError));
        assert_eq!(site.attempts.keys(), [attempt_key(1)]);
    }

    #[test]
    fn a_session_that_cannot_be_stored_is_an_error() {
        let site = Site::with_a_code_sent_to_ana();
        site.sessions.fail();

        let checked = site.check(RIGHT, Duration::ZERO);

        assert_eq!(checked, Err(RepositoryError));
    }
}
