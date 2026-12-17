//! The limits on what a **Member** says about a **Solution** and on the checks of
//! **Repositories** they ask for (spec #333).

use time::Duration;

use crate::problems::PostingCaps;

/// The caps on saying that an existing **Solution** addresses a **Problem** (spec #333, "Who may
/// say a Solution addresses a Problem, and undo it"): a **Member** says 1 a minute and 10 a day,
/// or 5 on their first day. There is no cap across the site.
pub const ADDRESS_STATEMENT_CAPS: PostingCaps = PostingCaps::per_member(1, 5, 10);

/// The cap on checks of a **Repository** with its host (spec #333, "The Repository check"): a
/// **Member** asks for 20 a day, on their first day too, so that one person cannot spend the
/// hosts' allowance everybody's posts depend on. There is none across the site.
pub const REPOSITORY_CHECK_CAPS: PostingCaps = PostingCaps::per_member_daily(20);

/// How long the host's answer to a check serves the **Member** it answered, so that one check
/// serves both steps of proposing a **Solution**.
pub const CHECK_USABLE_FOR: Duration = Duration::hours(1);

/// How long a check is kept: a day, as long as the cap counts it, so the hourly cleanup deletes
/// only checks nothing looks at any more.
pub const CHECKS_KEPT_FOR: Duration = Duration::days(1);

/// How long the log of statements keeps that one was made: a day, as long as the cap counts it.
pub const STATEMENTS_LOGGED_FOR: Duration = Duration::days(1);

#[cfg(test)]
mod tests {
    use time::OffsetDateTime;

    use super::*;
    use crate::problems::{CapReached, PostingCap, StoredPosts, Wait};

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    /// What becomes of one more statement at [`NOW`] by a **Member** who consented
    /// `consented_ago`, beside the ones they made `said_ago`.
    fn judge(
        consented_ago: Duration,
        said_ago: &[Duration],
    ) -> Result<Option<PostingCap>, CapReached> {
        let said: Vec<_> = said_ago.iter().map(|ago| NOW - *ago).collect();
        ADDRESS_STATEMENT_CAPS
            .in_force(NOW - consented_ago, NOW)
            .judge(StoredPosts {
                across_the_site: &said,
                by_the_member: &said,
            })
    }

    /// `count` moments ago, one an hour, the latest an hour ago.
    fn hourly(count: i64) -> Vec<Duration> {
        (1..=count).map(Duration::hours).collect()
    }

    const SETTLED: Duration = Duration::days(30);
    const ON_FIRST_DAY: Duration = Duration::hours(6);

    #[test]
    fn a_member_says_one_a_minute() {
        assert_eq!(judge(SETTLED, &[Duration::minutes(1)]), Ok(None));
        assert_eq!(
            judge(SETTLED, &[Duration::seconds(59)]),
            Err(CapReached::PerMinute(Wait::Minutes(1)))
        );
    }

    #[test]
    fn the_tenth_of_a_day_fits_and_the_eleventh_is_refused() {
        assert_eq!(judge(SETTLED, &hourly(9)), Ok(None));
        // The oldest was said 10 hours ago, so it leaves the day in 14.
        assert_eq!(
            judge(SETTLED, &hourly(10)),
            Err(CapReached::PerDay(Wait::Hours(14)))
        );
    }

    #[test]
    fn the_fifth_of_a_first_day_fits_and_the_sixth_is_refused() {
        assert_eq!(judge(ON_FIRST_DAY, &hourly(4)), Ok(None));
        // The first day ends in 18 hours, before the oldest leaves the day in 19.
        assert_eq!(
            judge(ON_FIRST_DAY, &hourly(5)),
            Err(CapReached::FirstDay(Wait::Hours(18)))
        );
    }

    #[test]
    fn however_many_the_whole_site_says_a_member_says_one_more() {
        let site = vec![NOW - Duration::seconds(1); 1_000];

        let judged = ADDRESS_STATEMENT_CAPS
            .in_force(NOW - SETTLED, NOW)
            .judge(StoredPosts {
                across_the_site: &site,
                by_the_member: &[],
            });

        assert_eq!(judged, Ok(None));
        assert_eq!(ADDRESS_STATEMENT_CAPS.site_wide(), None);
    }

    #[test]
    fn a_check_is_kept_for_as_long_as_the_cap_counts_it_or_it_is_usable() {
        for consented_ago in [SETTLED, ON_FIRST_DAY] {
            let cap = REPOSITORY_CHECK_CAPS.in_force(NOW - consented_ago, NOW);

            assert!(cap.counted_after() >= NOW - CHECKS_KEPT_FOR);
        }
        assert!(CHECK_USABLE_FOR <= CHECKS_KEPT_FOR);
    }

    #[test]
    fn the_caps_count_nothing_older_than_a_day() {
        for consented_ago in [SETTLED, ON_FIRST_DAY] {
            let caps = ADDRESS_STATEMENT_CAPS.in_force(NOW - consented_ago, NOW);

            assert_eq!(caps.counted_after(), NOW - Duration::days(1));
        }
    }
}
