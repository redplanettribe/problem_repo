//! The caps on writing **Comments** (ADR 0019), those directly under a **Post** and **Replies**
//! counted together, under a **Problem** and under a **Solution** alike.

use crate::problems::PostingCaps;

/// The caps that take the place of the form while one is reached: a **Member** writes 50 a day, or
/// 10 on their first day; the whole site takes 200 an hour and 600 a day.
///
/// The cap by the minute is not among them: whoever has just written two would land on a page that
/// tells them to wait, and keeps saying so until it is reloaded.
pub const COMMENT_FORM_CAPS: PostingCaps = PostingCaps::daily(10, 50, 200, 600);

/// The caps that judge a **Comment** when it is sent: those of [`COMMENT_FORM_CAPS`], and 2 a
/// minute for each **Member**.
pub const COMMENT_CAPS: PostingCaps = COMMENT_FORM_CAPS.and_per_minute(2);

#[cfg(test)]
mod tests {
    use time::{Duration, OffsetDateTime};

    use super::*;
    use crate::problems::{CapReached, PostingCap, StoredPosts, Wait};

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
    const SETTLED: Duration = Duration::days(30);
    const ON_FIRST_DAY: Duration = Duration::hours(6);

    /// `count` moments before [`NOW`], the latest `latest_ago` and each a second before the next.
    fn written(count: i64, latest_ago: Duration) -> Vec<OffsetDateTime> {
        (0..count)
            .map(|n| NOW - latest_ago - Duration::seconds(n))
            .collect()
    }

    /// What `caps` say of one more at [`NOW`] by a **Member** who consented `consented_ago` and
    /// wrote each of `by_the_member`, on a site where nobody else wrote.
    fn judge_member(
        caps: PostingCaps,
        consented_ago: Duration,
        by_the_member: &[OffsetDateTime],
    ) -> Result<Option<PostingCap>, CapReached> {
        caps.in_force(NOW - consented_ago, NOW).judge(StoredPosts {
            across_the_site: by_the_member,
            by_the_member,
        })
    }

    /// What `caps` say of one more at [`NOW`] by a **Member** who wrote none, beside
    /// `across_the_site` by others.
    fn judge_site(
        caps: PostingCaps,
        across_the_site: &[OffsetDateTime],
    ) -> Result<Option<PostingCap>, CapReached> {
        caps.in_force(NOW - SETTLED, NOW).judge(StoredPosts {
            across_the_site,
            by_the_member: &[],
        })
    }

    #[test]
    fn the_second_of_a_minute_fits_and_the_third_is_refused_only_when_sent() {
        let ago = Duration::seconds(10);
        assert_eq!(
            judge_member(COMMENT_CAPS, SETTLED, &written(1, ago)),
            Ok(None)
        );
        assert_eq!(
            judge_member(COMMENT_CAPS, SETTLED, &written(2, ago)),
            Err(CapReached::PerMinute(Wait::Minutes(1)))
        );
        assert_eq!(
            judge_member(COMMENT_FORM_CAPS, SETTLED, &written(2, ago)),
            Ok(None)
        );
    }

    #[test]
    fn the_fiftieth_of_a_day_fits_and_the_next_is_refused_on_the_form_too() {
        let ago = Duration::hours(4);
        for caps in [COMMENT_CAPS, COMMENT_FORM_CAPS] {
            assert_eq!(judge_member(caps, SETTLED, &written(49, ago)), Ok(None));
            assert_eq!(
                judge_member(caps, SETTLED, &written(50, ago)),
                Err(CapReached::PerDay(Wait::Hours(20)))
            );
        }
    }

    #[test]
    fn the_tenth_of_a_first_day_fits_and_the_next_is_refused_on_the_form_too() {
        let ago = Duration::hours(4);
        for caps in [COMMENT_CAPS, COMMENT_FORM_CAPS] {
            assert_eq!(judge_member(caps, ON_FIRST_DAY, &written(9, ago)), Ok(None));
            // The first day ends in 18 hours, before the oldest leaves the day in 20.
            assert_eq!(
                judge_member(caps, ON_FIRST_DAY, &written(10, ago)),
                Err(CapReached::FirstDay(Wait::Hours(18)))
            );
        }
    }

    #[test]
    fn the_two_hundredth_of_an_hour_fills_the_sites_cap_and_the_next_is_refused() {
        let ago = Duration::minutes(30);
        for caps in [COMMENT_CAPS, COMMENT_FORM_CAPS] {
            assert_eq!(judge_site(caps, &written(198, ago)), Ok(None));
            let filled = judge_site(caps, &written(199, ago))
                .map(|cap| cap.map(|cap| (cap.limit(), cap.window())));
            assert_eq!(filled, Ok(Some((200, Duration::hours(1)))));
            assert_eq!(
                judge_site(caps, &written(200, ago)),
                Err(CapReached::SiteWide(Wait::Minutes(27)))
            );
        }
    }

    #[test]
    fn the_six_hundredth_of_a_day_fills_the_sites_cap_and_the_next_is_refused() {
        let ago = Duration::hours(4);
        for caps in [COMMENT_CAPS, COMMENT_FORM_CAPS] {
            assert_eq!(judge_site(caps, &written(598, ago)), Ok(None));
            let filled = judge_site(caps, &written(599, ago))
                .map(|cap| cap.map(|cap| (cap.limit(), cap.window())));
            assert_eq!(filled, Ok(Some((600, Duration::days(1)))));
            assert_eq!(
                judge_site(caps, &written(600, ago)),
                Err(CapReached::SiteWide(Wait::Hours(20)))
            );
        }
    }
}
