use time::{Duration, OffsetDateTime};

use super::ports::{LoginAttemptRepository, LoginCodeSender, RepositoryError, SendsCounted};
use crate::members::{
    EmailAddress, LoginAttempt, LoginAttemptTokenHash, LoginCode, LoginCodeHash, LoginDestination,
    SendCap,
};

/// What "send me a code" asks for: a **Login code** for an address, for one browser.
///
/// The caller issues the token and the code, and hashes them, so the use case draws nothing at
/// random and hashes nothing.
#[derive(Debug, Clone)]
pub struct LoginCodeRequest<'a> {
    /// The address to send the code to.
    pub address: EmailAddress,
    /// The client that asks, as the adapter groups it (ADR 0015).
    pub client: &'a str,
    /// The key of the attempt this starts: the hash of the token the browser is handed.
    pub token_hash: LoginAttemptTokenHash,
    /// The code to send.
    pub code: LoginCode,
    /// What is stored of the code.
    pub code_hash: LoginCodeHash,
    /// The key of the attempt this browser already had, if its cookie named one. Its code is
    /// void once the new one is sent.
    pub voids: Option<LoginAttemptTokenHash>,
    /// Where to return the person to once they are logged in. With `None`, it is where the
    /// attempt this voids was leading, so asking for the code again, or for another address,
    /// from the same browser does not drop it; with none either, the home page.
    pub destination: Option<LoginDestination>,
}

/// A **Login code** was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginCodeSent {
    /// It is the first code this browser asked for, for this address.
    First,
    /// It replaces the code this browser already had for the same address, which is now void.
    Replacement,
}

/// Why no **Login code** was sent. None of them depends on whether the address belongs to a
/// **Member**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SendLoginCodeError {
    /// A cap on the address or on the client is reached; another code may be asked for after
    /// `wait`.
    #[error("too many Login codes were asked for")]
    TooMany {
        /// How long until every cap on the address and on the client allows another code.
        wait: Duration,
    },
    /// The cap on the whole site is reached: nobody can be sent a code until its window rolls
    /// over. It is answered whatever the caps on the address and the client say, because
    /// waiting those out would not help.
    #[error("the site has sent as many Login codes as it may")]
    SiteCapReached,
    /// The sender could not take the code. The send is counted all the same, and the code this
    /// browser already had still works.
    #[error("the Login code could not be sent")]
    NotSent,
    /// Storage failed.
    #[error(transparent)]
    Repository(#[from] RepositoryError),
}

/// Sends a **Login code** to an address and starts the browser's attempt to log in with it,
/// at `now`, unless a cap is reached (ADR 0012, ADR 0015).
///
/// The same happens whether or not the address belongs to a **Member**: nothing here looks.
/// Once the new code is sent, the code the same browser had before is void; codes other
/// browsers asked for are untouched. Over a cap nothing is sent, stored or voided.
///
/// # Errors
///
/// [`SendLoginCodeError`] says why no code was sent.
pub async fn send_login_code<R: LoginAttemptRepository, S: LoginCodeSender>(
    attempts: &R,
    sender: &S,
    request: LoginCodeRequest<'_>,
    now: OffsetDateTime,
) -> Result<LoginCodeSent, SendLoginCodeError> {
    let across_the_site = SendsCounted::AcrossTheSite;
    if longest_wait(attempts, &SendCap::SITE_WIDE, across_the_site, now)
        .await?
        .is_some()
    {
        return Err(SendLoginCodeError::SiteCapReached);
    }
    let to_address = SendsCounted::ToAddress(&request.address);
    let from_client = SendsCounted::FromClient(request.client);
    let wait = longest_wait(attempts, &SendCap::PER_ADDRESS, to_address, now)
        .await?
        .max(longest_wait(attempts, &SendCap::PER_CLIENT, from_client, now).await?);
    if let Some(wait) = wait {
        return Err(SendLoginCodeError::TooMany { wait });
    }

    let destination = match (request.destination, request.voids) {
        (None, Some(earlier)) => attempts
            .find(earlier)
            .await?
            .and_then(|earlier| earlier.destination()),
        (destination, _) => destination,
    };
    let attempt = LoginAttempt::start(request.token_hash, request.address, request.code_hash, now)
        .leading_to(destination);
    // Stored and counted before it is sent, so a sender that keeps failing still meets the caps.
    attempts.start(&attempt, request.client, now).await?;
    sender
        .send(attempt.address(), request.code)
        .await
        .map_err(|_| SendLoginCodeError::NotSent)?;
    // Only now: had the send failed, the browser would be left with no code that works.
    let voided = match request.voids {
        Some(earlier) => attempts.void(earlier).await?,
        None => None,
    };
    Ok(if voided.as_ref() == Some(attempt.address()) {
        LoginCodeSent::Replacement
    } else {
        LoginCodeSent::First
    })
}

/// How long until every one of `caps` allows another of the `counted` codes, or `None` when
/// they all do at `now`.
async fn longest_wait<R: LoginAttemptRepository>(
    attempts: &R,
    caps: &[SendCap],
    counted: SendsCounted<'_>,
    now: OffsetDateTime,
) -> Result<Option<Duration>, RepositoryError> {
    let mut longest = None;
    for cap in caps {
        let filled_at = attempts
            .nth_latest_send(counted, cap.window_start(now), cap.limit())
            .await?;
        longest = longest.max(filled_at.map(|filled_at| cap.wait(filled_at, now)));
    }
    Ok(longest)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pollster::block_on;

    use super::super::fakes::{InMemoryLoginAttempts, InMemorySender, NOW, address, attempt_key};
    use super::*;

    const CLIENT: &str = "203.0.113.7";
    const SECOND: Duration = Duration::seconds(1);

    /// A request from the browser whose new token hashes to `attempt_key(seed)`.
    fn request(name: &str, seed: u8) -> LoginCodeRequest<'static> {
        LoginCodeRequest {
            address: address(name),
            client: CLIENT,
            token_hash: attempt_key(seed),
            code: LoginCode::new(123_456).unwrap(),
            code_hash: LoginCodeHash::new([seed; 32]),
            voids: None,
            destination: None,
        }
    }

    /// Attempts with `count` codes on record for `name`, from another client, the latest sent
    /// `latest_ago` ago and each one a minute before the next.
    fn sent_to(name: &str, count: u32, latest_ago: Duration) -> InMemoryLoginAttempts {
        (0..count).fold(InMemoryLoginAttempts::default(), |attempts, index| {
            let ago = latest_ago + Duration::minutes(1) * index;
            attempts.with_send(&address(name), "198.51.100.1", NOW - ago)
        })
    }

    /// Attempts with `count` codes on record that [`CLIENT`] asked for, each for another
    /// address, the latest sent `latest_ago` ago and each one a minute before the next.
    fn sent_from_the_client(count: u32, latest_ago: Duration) -> InMemoryLoginAttempts {
        (0..count).fold(InMemoryLoginAttempts::default(), |attempts, index| {
            let ago = latest_ago + Duration::minutes(1) * index;
            attempts.with_send(&address(&format!("otra{index}")), CLIENT, NOW - ago)
        })
    }

    /// Attempts with `count` codes on record, each for another address and client, all sent
    /// `ago` ago.
    fn sent_across_the_site(count: u32, ago: Duration) -> InMemoryLoginAttempts {
        (0..count).fold(InMemoryLoginAttempts::default(), |attempts, index| {
            let client = format!("client-{index}");
            attempts.with_send(&address(&format!("otra{index}")), &client, NOW - ago)
        })
    }

    fn send(
        attempts: &InMemoryLoginAttempts,
        sender: &InMemorySender,
        request: LoginCodeRequest<'_>,
    ) -> Result<LoginCodeSent, SendLoginCodeError> {
        block_on(send_login_code(attempts, sender, request, NOW))
    }

    #[test]
    fn the_code_is_sent_to_the_address_and_the_attempt_is_stored() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();

        let sent = send(&attempts, &sender, request("ana", 1)).unwrap();

        assert_eq!(sent, LoginCodeSent::First);
        assert_eq!(sender.sent(), [(address("ana"), "123456".to_owned())]);
        let attempt = attempts.attempt(attempt_key(1)).unwrap();
        assert_eq!(attempt.address(), &address("ana"));
        assert_eq!(attempt.code_hash(), LoginCodeHash::new([1; 32]));
        assert_eq!(attempt.code_expires_at(), NOW + Duration::minutes(10));
        assert_eq!(attempts.send_times(), [NOW]);
    }

    #[test]
    fn the_attempt_keeps_where_to_return_the_person_to() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();
        let on_the_way = LoginCodeRequest {
            destination: Some(LoginDestination::PostingForm),
            ..request("ana", 1)
        };

        send(&attempts, &sender, on_the_way).unwrap();

        let attempt = attempts.attempt(attempt_key(1)).unwrap();
        assert_eq!(attempt.destination(), Some(LoginDestination::PostingForm));
    }

    #[test]
    fn a_new_code_for_the_same_browser_keeps_where_its_earlier_attempt_was_leading() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();
        let on_the_way = LoginCodeRequest {
            destination: Some(LoginDestination::PostingForm),
            ..request("ana", 1)
        };
        block_on(send_login_code(
            &attempts,
            &sender,
            on_the_way,
            NOW - Duration::minutes(1),
        ))
        .unwrap();

        let again = LoginCodeRequest {
            voids: Some(attempt_key(1)),
            ..request("bea", 2)
        };
        send(&attempts, &sender, again).unwrap();

        let attempt = attempts.attempt(attempt_key(2)).unwrap();
        assert_eq!(attempt.destination(), Some(LoginDestination::PostingForm));
    }

    #[test]
    fn a_new_code_for_another_browser_does_not_take_an_attempts_destination() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();
        let on_the_way = LoginCodeRequest {
            destination: Some(LoginDestination::PostingForm),
            ..request("ana", 1)
        };
        block_on(send_login_code(
            &attempts,
            &sender,
            on_the_way,
            NOW - Duration::minutes(1),
        ))
        .unwrap();

        send(&attempts, &sender, request("ana", 2)).unwrap();

        assert_eq!(
            attempts.attempt(attempt_key(2)).unwrap().destination(),
            None
        );
    }

    #[test]
    fn a_new_code_for_the_same_browser_voids_its_earlier_one() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();
        send(&attempts, &sender, request("ana", 1)).unwrap();

        let again = LoginCodeRequest {
            voids: Some(attempt_key(1)),
            ..request("bea", 2)
        };
        let sent = send(&attempts, &sender, again).unwrap();

        assert_eq!(sent, LoginCodeSent::First);
        assert_eq!(attempts.keys(), [attempt_key(2)]);
    }

    #[test]
    fn a_new_code_for_the_same_browser_and_address_is_a_replacement() {
        let attempts = sent_to("ana", 0, Duration::ZERO);
        let sender = InMemorySender::default();
        block_on(send_login_code(
            &attempts,
            &sender,
            request("ana", 1),
            NOW - Duration::minutes(1),
        ))
        .unwrap();

        let again = LoginCodeRequest {
            voids: Some(attempt_key(1)),
            ..request("ana", 2)
        };
        let sent = send(&attempts, &sender, again).unwrap();

        assert_eq!(sent, LoginCodeSent::Replacement);
        assert_eq!(attempts.keys(), [attempt_key(2)]);
    }

    #[test]
    fn a_code_another_browser_asked_for_is_left_alone() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();
        block_on(send_login_code(
            &attempts,
            &sender,
            request("ana", 1),
            NOW - Duration::minutes(1),
        ))
        .unwrap();

        let sent = send(&attempts, &sender, request("ana", 2)).unwrap();

        assert_eq!(sent, LoginCodeSent::First);
        assert_eq!(attempts.keys(), [attempt_key(1), attempt_key(2)]);
    }

    #[test]
    fn a_cookie_that_names_no_attempt_voids_nothing() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();

        let stale = LoginCodeRequest {
            voids: Some(attempt_key(9)),
            ..request("ana", 1)
        };
        let sent = send(&attempts, &sender, stale).unwrap();

        assert_eq!(sent, LoginCodeSent::First);
        assert_eq!(attempts.keys(), [attempt_key(1)]);
    }

    #[test]
    fn an_address_is_sent_one_code_a_minute() {
        let attempts = sent_to("ana", 1, Duration::seconds(20));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        let wait = Duration::seconds(40);
        assert_eq!(outcome, Err(SendLoginCodeError::TooMany { wait }));
    }

    #[test]
    fn an_address_is_sent_another_code_once_a_minute_has_passed() {
        let attempts = sent_to("ana", 1, Duration::minutes(1));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Ok(LoginCodeSent::First));
    }

    #[test]
    fn an_address_is_sent_5_codes_an_hour() {
        // Sent 2, 3, 4, 5 and 6 minutes ago: the oldest leaves the hour in 54 minutes.
        let attempts = sent_to("ana", 5, Duration::minutes(2));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        let wait = Duration::minutes(54);
        assert_eq!(outcome, Err(SendLoginCodeError::TooMany { wait }));
    }

    #[test]
    fn an_address_is_sent_a_fifth_code_within_the_hour() {
        let attempts = sent_to("ana", 4, Duration::minutes(2));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Ok(LoginCodeSent::First));
    }

    #[test]
    fn an_address_is_sent_10_codes_a_day() {
        // One every 2 hours, the latest 2 hours ago and the oldest 20: it leaves the day in 4.
        let attempts = (1..=10).fold(InMemoryLoginAttempts::default(), |attempts, index| {
            attempts.with_send(
                &address("ana"),
                "198.51.100.1",
                NOW - Duration::hours(2) * index,
            )
        });
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        let wait = Duration::hours(4);
        assert_eq!(outcome, Err(SendLoginCodeError::TooMany { wait }));
    }

    #[test]
    fn the_caps_on_one_address_do_not_count_the_codes_sent_to_another() {
        let attempts = sent_to("bea", 5, Duration::seconds(20));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Ok(LoginCodeSent::First));
    }

    #[test]
    fn a_client_is_sent_20_codes_an_hour() {
        // Sent 5 to 24 minutes ago: the oldest leaves the hour in 36 minutes.
        let attempts = sent_from_the_client(20, Duration::minutes(5));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        let wait = Duration::minutes(36);
        assert_eq!(outcome, Err(SendLoginCodeError::TooMany { wait }));
    }

    #[test]
    fn a_client_is_sent_a_twentieth_code_within_the_hour() {
        let attempts = sent_from_the_client(19, Duration::minutes(5));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Ok(LoginCodeSent::First));
    }

    #[test]
    fn a_client_is_sent_50_codes_a_day() {
        // One every 20 minutes, the latest 2 hours ago: the oldest was sent 18 hours and
        // 20 minutes ago, so it leaves the day in 5 hours and 40 minutes.
        let attempts = (0..50).fold(InMemoryLoginAttempts::default(), |attempts, index| {
            let ago = Duration::hours(2) + Duration::minutes(20) * index;
            attempts.with_send(&address(&format!("otra{index}")), CLIENT, NOW - ago)
        });
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        let wait = Duration::hours(5) + Duration::minutes(40);
        assert_eq!(outcome, Err(SendLoginCodeError::TooMany { wait }));
    }

    #[test]
    fn the_wait_is_the_longest_any_cap_on_the_address_or_the_client_asks_for() {
        // The address waits 40 seconds for its minute; the client 36 minutes for its hour.
        let attempts = sent_from_the_client(20, Duration::minutes(5)).with_send(
            &address("ana"),
            "198.51.100.1",
            NOW - Duration::seconds(20),
        );
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        let wait = Duration::minutes(36);
        assert_eq!(outcome, Err(SendLoginCodeError::TooMany { wait }));
    }

    #[test]
    fn the_site_sends_300_codes_an_hour() {
        let attempts = sent_across_the_site(300, Duration::minutes(30));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Err(SendLoginCodeError::SiteCapReached));
    }

    #[test]
    fn the_site_sends_a_300th_code_within_the_hour() {
        let attempts = sent_across_the_site(299, Duration::minutes(30));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Ok(LoginCodeSent::First));
    }

    #[test]
    fn the_site_sends_1000_codes_a_day() {
        let attempts = sent_across_the_site(1_000, Duration::hours(12));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Err(SendLoginCodeError::SiteCapReached));
    }

    #[test]
    fn a_code_sent_a_day_ago_counts_against_no_cap() {
        let attempts = sent_across_the_site(1_000, Duration::days(1));
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Ok(LoginCodeSent::First));
    }

    #[test]
    fn a_send_over_a_cap_sends_nothing_stores_nothing_and_voids_nothing() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();
        block_on(send_login_code(
            &attempts,
            &sender,
            request("ana", 1),
            NOW - SECOND,
        ))
        .unwrap();

        let again = LoginCodeRequest {
            voids: Some(attempt_key(1)),
            ..request("ana", 2)
        };
        let outcome = send(&attempts, &sender, again);

        let wait = Duration::seconds(59);
        assert_eq!(outcome, Err(SendLoginCodeError::TooMany { wait }));
        assert_eq!(sender.sent().len(), 1);
        assert_eq!(attempts.keys(), [attempt_key(1)]);
        assert_eq!(attempts.send_times(), [NOW - SECOND]);
    }

    #[test]
    fn the_site_wide_cap_is_answered_even_when_the_address_must_wait_too() {
        let attempts = sent_across_the_site(300, Duration::minutes(30)).with_send(
            &address("ana"),
            "198.51.100.1",
            NOW - Duration::seconds(20),
        );
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Err(SendLoginCodeError::SiteCapReached));
    }

    #[test]
    fn a_code_the_sender_cannot_take_leaves_the_browsers_earlier_code_working() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();
        block_on(send_login_code(
            &attempts,
            &sender,
            request("ana", 1),
            NOW - Duration::minutes(1),
        ))
        .unwrap();
        sender.fail();

        let again = LoginCodeRequest {
            voids: Some(attempt_key(1)),
            ..request("ana", 2)
        };
        let outcome = send(&attempts, &sender, again);

        assert_eq!(outcome, Err(SendLoginCodeError::NotSent));
        assert!(attempts.attempt(attempt_key(1)).is_some());
    }

    #[test]
    fn a_code_the_sender_cannot_take_is_an_error_and_still_counts_against_the_caps() {
        let attempts = InMemoryLoginAttempts::default();
        let sender = InMemorySender::default();
        sender.fail();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(outcome, Err(SendLoginCodeError::NotSent));
        assert_eq!(attempts.send_times(), [NOW]);
    }

    #[test]
    fn a_repository_that_fails_is_an_error_and_nothing_is_sent() {
        let attempts = InMemoryLoginAttempts::default();
        attempts.fail();
        let sender = InMemorySender::default();

        let outcome = send(&attempts, &sender, request("ana", 1));

        assert_eq!(
            outcome,
            Err(SendLoginCodeError::Repository(RepositoryError))
        );
        assert_eq!(sender.sent(), []);
    }
}
