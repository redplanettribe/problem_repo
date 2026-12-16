//! What a host says of the requests it still allows: GitHub and GitLab.com in a header for the
//! number left and one for when it starts over, Codeberg in the one `RateLimit` header of the
//! IETF's draft, and any of them in `Retry-After` when it refuses.

use axum::http::{HeaderMap, StatusCode, header};
use time::format_description::well_known::Rfc2822;
use time::{Duration, OffsetDateTime};

/// How long a host that says its limit is spent and names no time to come is left alone: what
/// GitHub documents.
pub const UNNAMED_WAIT: Duration = Duration::minutes(1);

/// The anonymous requests a host still allows, as one answer of it says.
#[derive(Debug, PartialEq, Eq)]
pub struct Allowance {
    /// How many are left, when the host says it.
    pub left: Option<u64>,
    /// When the host may be asked again, when it says its limit is spent.
    pub spent_until: Option<OffsetDateTime>,
}

impl Allowance {
    /// What an answer with `status` and `headers`, received `now`, says.
    pub fn read(status: StatusCode, headers: &HeaderMap, now: OffsetDateTime) -> Self {
        let windows = windows(headers, now);
        let retry_after = matches!(
            status,
            StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
        )
        .then(|| retry_after(headers, now))
        .flatten();
        let refused_for_the_limit = status == StatusCode::TOO_MANY_REQUESTS;
        let is_spent = refused_for_the_limit
            || retry_after.is_some()
            || windows.iter().any(|window| window.left == 0);
        let named = windows
            .iter()
            .filter(|window| window.left == 0)
            .filter_map(|window| window.starts_over)
            .chain(retry_after)
            .filter(|until| *until > now)
            .max();
        Self {
            left: windows.iter().map(|window| window.left).min(),
            spent_until: is_spent
                .then(|| named.or_else(|| now.checked_add(UNNAMED_WAIT)))
                .flatten(),
        }
    }
}

/// A number of requests left, and when the count starts over.
struct Window {
    left: u64,
    starts_over: Option<OffsetDateTime>,
}

fn windows(headers: &HeaderMap, now: OffsetDateTime) -> Vec<Window> {
    let counted = [
        ("x-ratelimit-remaining", "x-ratelimit-reset"),
        ("ratelimit-remaining", "ratelimit-reset"),
    ]
    .into_iter()
    .filter_map(|(left, starts_over)| {
        Some(Window {
            left: number(headers, left)?,
            starts_over: number(headers, starts_over)
                .and_then(|epoch| i64::try_from(epoch).ok())
                .and_then(|epoch| OffsetDateTime::from_unix_timestamp(epoch).ok()),
        })
    });
    let drafted = headers
        .get_all("ratelimit")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|policy| {
            Some(Window {
                left: parameter(policy, "r")?,
                starts_over: parameter(policy, "t").and_then(|seconds| after(now, seconds)),
            })
        });
    counted.chain(drafted).collect()
}

fn number(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

/// The parameter `name` of one policy of a `RateLimit` header, such as `"baseline";r=1999;t=600`.
fn parameter(policy: &str, name: &str) -> Option<u64> {
    policy
        .split(';')
        .filter_map(|parameter| parameter.split_once('='))
        .find(|(key, _)| key.trim() == name)
        .and_then(|(_, value)| value.trim().parse().ok())
}

/// The moment `Retry-After` names, which may be in seconds or a date.
fn retry_after(headers: &HeaderMap, now: OffsetDateTime) -> Option<OffsetDateTime> {
    if let Some(seconds) = number(headers, header::RETRY_AFTER.as_str()) {
        return after(now, seconds);
    }
    let date = headers.get(header::RETRY_AFTER)?.to_str().ok()?;
    OffsetDateTime::parse(date, &Rfc2822).ok()
}

fn after(now: OffsetDateTime, seconds: u64) -> Option<OffsetDateTime> {
    now.checked_add(Duration::seconds(i64::try_from(seconds).ok()?))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use time::macros::datetime;

    use super::*;

    const NOW: OffsetDateTime = datetime!(2026-12-16 12:00 UTC);

    fn read(status: StatusCode, headers: &[(&'static str, &str)]) -> Allowance {
        let headers = headers
            .iter()
            .map(|(name, value)| (name.parse().unwrap(), value.parse().unwrap()))
            .collect();
        Allowance::read(status, &headers, NOW)
    }

    #[test]
    fn an_answer_with_requests_left_says_how_many() {
        let github = [
            ("x-ratelimit-remaining", "59"),
            ("x-ratelimit-reset", "1797442114"),
        ];
        let gitlab = [
            ("ratelimit-remaining", "499"),
            ("ratelimit-reset", "1797438540"),
        ];
        let codeberg = [
            ("ratelimit-policy", r#""baseline";q=2000;w=600"#),
            ("ratelimit", r#""baseline";r=1999;t=600"#),
        ];

        for (headers, left) in [(&github, 59), (&gitlab, 499), (&codeberg, 1999)] {
            let allowance = read(StatusCode::OK, headers);

            assert_eq!(allowance.left, Some(left));
            assert_eq!(allowance.spent_until, None);
        }
    }

    #[test]
    fn an_answer_that_says_nothing_of_a_limit_has_none() {
        let nothing = Allowance {
            left: None,
            spent_until: None,
        };

        assert_eq!(read(StatusCode::OK, &[]), nothing);
        assert_eq!(read(StatusCode::FORBIDDEN, &[]), nothing);
        assert_eq!(
            read(StatusCode::OK, &[("ratelimit", "what is this")]),
            nothing
        );
    }

    #[test]
    fn the_last_request_allowed_names_when_the_count_starts_over() {
        let an_hour_on = datetime!(2026-12-16 13:00 UTC);
        let epoch = an_hour_on.unix_timestamp().to_string();

        for headers in [
            vec![
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", epoch.as_str()),
            ],
            vec![
                ("ratelimit-remaining", "0"),
                ("ratelimit-reset", epoch.as_str()),
            ],
            vec![("ratelimit", r#""burst";r=3;t=9000, "baseline";r=0;t=3600"#)],
        ] {
            let allowance = read(StatusCode::OK, &headers);

            assert_eq!(allowance.left, Some(0), "{headers:?}");
            assert_eq!(allowance.spent_until, Some(an_hour_on), "{headers:?}");
        }
    }

    #[test]
    fn a_refusal_names_its_time_in_retry_after_in_seconds_or_as_a_date() {
        for (value, until) in [
            ("90", datetime!(2026-12-16 12:01:30 UTC)),
            (
                "Wed, 16 Dec 2026 12:05:00 GMT",
                datetime!(2026-12-16 12:05 UTC),
            ),
        ] {
            for status in [StatusCode::FORBIDDEN, StatusCode::TOO_MANY_REQUESTS] {
                let allowance = read(status, &[("retry-after", value)]);

                assert_eq!(allowance.spent_until, Some(until), "{status} {value}");
            }
        }
    }

    #[test]
    fn a_spent_limit_that_names_no_time_to_come_is_spent_for_a_minute() {
        let in_a_minute = Some(datetime!(2026-12-16 12:01 UTC));
        let past = [("ratelimit-remaining", "0"), ("ratelimit-reset", "1")];

        for headers in [&past[..0], &past[..1], &past[..]] {
            let allowance = read(StatusCode::TOO_MANY_REQUESTS, headers);

            assert_eq!(allowance.spent_until, in_a_minute, "{headers:?}");
        }
    }

    #[test]
    fn a_time_past_what_a_clock_can_hold_is_no_time() {
        let far = u64::MAX.to_string();

        let allowance = read(StatusCode::FORBIDDEN, &[("retry-after", &far)]);

        assert_eq!(allowance.spent_until, None);
    }
}
