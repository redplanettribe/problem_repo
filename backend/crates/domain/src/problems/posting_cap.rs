use time::{Duration, OffsetDateTime};

/// A cap on how many posts are stored within a rolling window (ADR 0019), counted from the
/// stored posts themselves, as ADR 0015 counts sent **Login codes**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostingCap {
    limit: u32,
    window: Duration,
}

impl PostingCap {
    pub(super) const fn new(limit: u32, window: Duration) -> Self {
        Self { limit, window }
    }

    /// How many posts the cap allows within the window.
    #[must_use]
    pub const fn limit(&self) -> u32 {
        self.limit
    }

    /// How long the rolling window is.
    #[must_use]
    pub const fn window(&self) -> Duration {
        self.window
    }

    /// The moment the window that ends at `now` started. A post stored at or before it no
    /// longer counts.
    fn window_start(&self, now: OffsetDateTime) -> OffsetDateTime {
        now - self.window
    }

    /// The posts of `posted_at` the cap counts at `now`, newest first.
    fn counted(&self, posted_at: &[OffsetDateTime], now: OffsetDateTime) -> Vec<OffsetDateTime> {
        let start = self.window_start(now);
        let mut counted: Vec<_> = posted_at.iter().copied().filter(|at| *at > start).collect();
        counted.sort_unstable_by(|a, b| b.cmp(a));
        counted
    }

    /// How long until one more post fits, when the cap is reached at `now`.
    fn wait(&self, posted_at: &[OffsetDateTime], now: OffsetDateTime) -> Option<Duration> {
        self.wait_for(posted_at, now, 1)
    }

    /// How long until `more` posts fit at once, when they do not fit at `now`: what a cap on
    /// posts asks for one more, and the cap on new **Tags** for a form's new Tags, counted
    /// alike. The count falls to `limit - more` when the one that is `limit - more + 1`-th
    /// newest leaves the window, so a cap that several landing at once overshot waits for the
    /// right one. `more` is at most the limit.
    pub(super) fn wait_for(
        &self,
        posted_at: &[OffsetDateTime],
        now: OffsetDateTime,
        more: u32,
    ) -> Option<Duration> {
        let counted = self.counted(posted_at, now);
        let fits = u32::try_from(counted.len())
            .ok()
            .and_then(|counted| counted.checked_add(more))
            .is_some_and(|total| total <= self.limit);
        if fits {
            return None;
        }
        let index = usize::try_from(self.limit.saturating_sub(more)).ok()?;
        counted.get(index).map(|at| *at + self.window - now)
    }

    /// Whether one more post at `now` brings the count to the limit exactly.
    fn filled_by_one_more(&self, posted_at: &[OffsetDateTime], now: OffsetDateTime) -> bool {
        let counted = self.counted(posted_at, now).len();
        u32::try_from(counted).is_ok_and(|counted| counted + 1 == self.limit)
    }
}

/// How long a **Member's** first day lasts: the 24 hours after they consented, during which
/// the tighter daily cap applies (ADR 0019). Accepting a changed **Privacy notice** moves the
/// date they consented, so it starts again then.
pub const FIRST_DAY: Duration = Duration::days(1);

/// The caps on one kind of post (ADR 0019): per **Member**, tighter on their first day, and
/// across the whole site when the kind has such a cap. The numbers are constants, not
/// configuration, and nobody is exempt.
///
/// A **Solution** takes [`PostingCaps::POSTS`], counted apart from **Problems**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostingCaps {
    /// `None` for a kind of post with no cap by the minute, as an **Image**.
    per_minute: Option<PostingCap>,
    first_day: PostingCap,
    per_day: PostingCap,
    /// `None` for a kind of post the whole site takes any number of, as the statements that a
    /// **Solution** addresses a **Problem**.
    site_wide: Option<[PostingCap; 2]>,
}

impl PostingCaps {
    /// The caps on posting **Problems**, and on posting **Solutions**: a **Member** posts 1 a
    /// minute and 5 a day, or 2 a day on their [`FIRST_DAY`]; the whole site takes 60 an hour
    /// and 200 a day.
    pub const POSTS: Self = Self {
        per_minute: Some(PostingCap::new(1, Duration::minutes(1))),
        first_day: PostingCap::new(2, Duration::days(1)),
        per_day: PostingCap::new(5, Duration::days(1)),
        site_wide: Some([
            PostingCap::new(60, Duration::hours(1)),
            PostingCap::new(200, Duration::days(1)),
        ]),
    };

    /// Caps by the day alone: a **Member** posts `per_day` a day, or `first_day` on their
    /// [`FIRST_DAY`]; the whole site takes `site_per_hour` an hour and `site_per_day` a day.
    /// Another feature names its numbers with it, as the **Images** do.
    #[must_use]
    pub const fn daily(
        first_day: u32,
        per_day: u32,
        site_per_hour: u32,
        site_per_day: u32,
    ) -> Self {
        Self {
            per_minute: None,
            first_day: PostingCap::new(first_day, Duration::days(1)),
            per_day: PostingCap::new(per_day, Duration::days(1)),
            site_wide: Some([
                PostingCap::new(site_per_hour, Duration::hours(1)),
                PostingCap::new(site_per_day, Duration::days(1)),
            ]),
        }
    }

    /// These caps and one by the minute: a **Member** posts `per_minute` a minute too. The
    /// **Comments** build theirs with it on [`PostingCaps::daily`], whose caps alone close their
    /// form.
    #[must_use]
    pub const fn and_per_minute(self, per_minute: u32) -> Self {
        Self {
            per_minute: Some(PostingCap::new(per_minute, Duration::minutes(1))),
            ..self
        }
    }

    /// Caps on each **Member** alone, with none across the site: a **Member** posts
    /// `per_minute` a minute and `per_day` a day, or `first_day` on their [`FIRST_DAY`].
    #[must_use]
    pub const fn per_member(per_minute: u32, first_day: u32, per_day: u32) -> Self {
        Self {
            per_minute: Some(PostingCap::new(per_minute, Duration::minutes(1))),
            first_day: PostingCap::new(first_day, Duration::days(1)),
            per_day: PostingCap::new(per_day, Duration::days(1)),
            site_wide: None,
        }
    }

    /// A cap on each **Member** by the day alone, with none across the site: `per_day` a day, on
    /// their [`FIRST_DAY`] too.
    #[must_use]
    pub const fn per_member_daily(per_day: u32) -> Self {
        let per_day = PostingCap::new(per_day, Duration::days(1));
        Self {
            per_minute: None,
            first_day: per_day,
            per_day,
            site_wide: None,
        }
    }

    /// The caps of the whole site, the hourly one then the daily one, or `None` when the kind
    /// of post has none.
    #[must_use]
    pub const fn site_wide(&self) -> Option<[PostingCap; 2]> {
        self.site_wide
    }

    /// The caps in force at `now` for a **Member** who consented at `consented_at`. Their
    /// first day ends exactly [`FIRST_DAY`] after it.
    #[must_use]
    pub fn in_force(self, consented_at: OffsetDateTime, now: OffsetDateTime) -> CapsInForce {
        let first_day_ends = consented_at + FIRST_DAY;
        let on_first_day = now < first_day_ends;
        let daily = if on_first_day {
            (MemberCap::FirstDay, self.first_day)
        } else {
            (MemberCap::PerDay, self.per_day)
        };
        CapsInForce {
            site_wide: self.site_wide,
            member: [
                Some(daily),
                self.per_minute.map(|cap| (MemberCap::PerMinute, cap)),
            ],
            after_first_day: on_first_day.then_some((first_day_ends, self.per_day)),
            now,
        }
    }
}

/// Which of a **Member's** caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MemberCap {
    PerMinute,
    FirstDay,
    PerDay,
}

/// The caps that hold for one **Member** posting at one moment, which judge one more post
/// against the posts already stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapsInForce {
    site_wide: Option<[PostingCap; 2]>,
    /// The daily cap in force, and the cap by the minute when the kind of post has one.
    member: [Option<(MemberCap, PostingCap)>; 2],
    /// On the first day, when it ends and the daily cap that holds after it.
    after_first_day: Option<(OffsetDateTime, PostingCap)>,
    now: OffsetDateTime,
}

/// The posts already stored that the caps count: when each was posted. A post the storage
/// leaves out because it was stored at or before [`CapsInForce::counted_after`] changes
/// nothing.
#[derive(Debug, Clone, Copy)]
pub struct StoredPosts<'a> {
    /// Every post on the site, a **Hidden** one and a **Removed** one included.
    pub across_the_site: &'a [OffsetDateTime],
    /// The posts of the **Member** posting, a **Hidden** one and a **Removed** one included.
    pub by_the_member: &'a [OffsetDateTime],
}

impl CapsInForce {
    /// A post stored at or before this moment counts toward no cap in force.
    #[must_use]
    pub fn counted_after(&self) -> OffsetDateTime {
        let longest = self
            .site_wide
            .iter()
            .flatten()
            .chain(self.member.iter().flatten().map(|(_, cap)| cap))
            .map(PostingCap::window)
            .max()
            .unwrap_or(Duration::ZERO);
        self.now - longest
    }

    /// Whether one more post fits beside the `stored` ones, and if so the site-wide cap it
    /// fills, the one with the longest window when it fills both, so that the **Operator**
    /// is told once.
    ///
    /// # Errors
    ///
    /// [`CapReached`] naming the cap that refuses it and the wait. A site-wide cap is answered
    /// before the **Member's**, since waiting the Member's out would not help; among caps of
    /// the same kind, the one with the longest wait.
    pub fn judge(&self, stored: StoredPosts<'_>) -> Result<Option<PostingCap>, CapReached> {
        let now = self.now;
        let site_wait = self
            .site_wide
            .iter()
            .flatten()
            .filter_map(|cap| cap.wait(stored.across_the_site, now))
            .max();
        if let Some(wait) = site_wait {
            return Err(CapReached::SiteWide(Wait::rounded_up(wait)));
        }
        let member_wait = self
            .member
            .iter()
            .flatten()
            .filter_map(|(which, cap)| {
                let wait = cap.wait(stored.by_the_member, now)?;
                let wait = match which {
                    MemberCap::FirstDay => self.first_day_wait(wait, stored.by_the_member),
                    MemberCap::PerMinute | MemberCap::PerDay => wait,
                };
                Some((wait, *which))
            })
            .max_by_key(|(wait, _)| *wait);
        if let Some((wait, which)) = member_wait {
            let wait = Wait::rounded_up(wait);
            return Err(match which {
                MemberCap::PerMinute => CapReached::PerMinute(wait),
                MemberCap::FirstDay => CapReached::FirstDay(wait),
                MemberCap::PerDay => CapReached::PerDay(wait),
            });
        }
        // Posts other Members land in the same instant may step over the limit together, and
        // then none fills it exactly and the Operator is not told: the overshoot ADR 0019
        // accepts.
        Ok(self
            .site_wide
            .iter()
            .flatten()
            .filter(|cap| cap.filled_by_one_more(stored.across_the_site, now))
            .max_by_key(|cap| cap.window())
            .copied())
    }

    /// The wait under the first day's cap, `wait` until a post leaves its window, unless the
    /// first day ends sooner and the daily cap after it has room by then.
    fn first_day_wait(&self, wait: Duration, by_the_member: &[OffsetDateTime]) -> Duration {
        let Some((ends, per_day)) = self.after_first_day else {
            return wait;
        };
        let until_end = ends - self.now;
        let after_it = per_day
            .wait(by_the_member, self.now)
            .map_or(until_end, |per_day_wait| per_day_wait.max(until_end));
        wait.min(after_it)
    }
}

/// The cap that refused a post, and how long until one more fits. Nothing was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapReached {
    /// The whole site took as many posts as it allows: posting is closed for everyone.
    SiteWide(Wait),
    /// The **Member** posted as many within the last minute as it allows, which is one but for
    /// **Comments**.
    PerMinute(Wait),
    /// The **Member**, on their first day, posted as many as that day allows.
    FirstDay(Wait),
    /// The **Member** posted as many as a day allows.
    PerDay(Wait),
}

impl CapReached {
    /// How long until one more post fits.
    #[must_use]
    pub const fn wait(&self) -> Wait {
        match self {
            Self::SiteWide(wait)
            | Self::PerMinute(wait)
            | Self::FirstDay(wait)
            | Self::PerDay(wait) => *wait,
        }
    }
}

/// A wait as the site tells it, rounded up: in minutes under an hour, in hours otherwise.
/// The shorter of two is the lesser, so minutes come before hours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wait {
    /// From 1 to 59 minutes.
    Minutes(u32),
    /// 1 hour or more.
    Hours(u32),
}

impl Wait {
    /// `wait` rounded up as the copy says it: 59 minutes and a second is an hour. A wait of
    /// nothing or less is a minute, since a refused post never fits at once.
    #[must_use]
    pub fn rounded_up(wait: Duration) -> Self {
        let minutes = whole_units_rounded_up(wait, Duration::MINUTE).max(1);
        if minutes < 60 {
            Self::Minutes(minutes)
        } else {
            Self::Hours(whole_units_rounded_up(wait, Duration::HOUR))
        }
    }
}

pub(super) fn whole_units_rounded_up(wait: Duration, unit: Duration) -> u32 {
    let wait = wait.whole_nanoseconds().max(0);
    let unit = unit.whole_nanoseconds();
    u32::try_from((wait + unit - 1) / unit).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    /// A moment long after [`NOW`].
    fn later() -> OffsetDateTime {
        NOW + Duration::days(30)
    }

    /// The caps of a **Member** who consented at [`NOW`], past their first day, posting at
    /// [`later`].
    fn settled() -> CapsInForce {
        PostingCaps::POSTS.in_force(NOW, later())
    }

    /// The caps of a **Member** who consented an hour before [`later`].
    fn new_member() -> CapsInForce {
        PostingCaps::POSTS.in_force(later() - Duration::hours(1), later())
    }

    /// `count` posts, the latest `latest_ago` before [`later`] and each `apart` before the
    /// next.
    fn posts(count: u32, latest_ago: Duration, apart: Duration) -> Vec<OffsetDateTime> {
        (0..count)
            .map(|n| later() - latest_ago - apart * n)
            .collect()
    }

    fn by_member(posts: &[OffsetDateTime]) -> StoredPosts<'_> {
        StoredPosts {
            across_the_site: posts,
            by_the_member: posts,
        }
    }

    fn across_the_site(posts: &[OffsetDateTime]) -> StoredPosts<'_> {
        StoredPosts {
            across_the_site: posts,
            by_the_member: &[],
        }
    }

    fn caps(caps: &[PostingCap]) -> Vec<(u32, Duration)> {
        caps.iter().map(|cap| (cap.limit(), cap.window())).collect()
    }

    #[test]
    fn a_member_posts_1_a_minute_and_5_a_day_or_2_on_their_first_day() {
        let caps = PostingCaps::POSTS;

        assert_eq!(
            self::caps(&[caps.per_minute.unwrap(), caps.per_day, caps.first_day]),
            [
                (1, Duration::seconds(60)),
                (5, Duration::seconds(86_400)),
                (2, Duration::seconds(86_400)),
            ]
        );
        assert_eq!(FIRST_DAY, Duration::hours(24));
    }

    #[test]
    fn the_site_takes_60_posts_an_hour_and_200_a_day() {
        assert_eq!(
            caps(&PostingCaps::POSTS.site_wide().unwrap()),
            [
                (60, Duration::seconds(3_600)),
                (200, Duration::seconds(86_400)),
            ]
        );
    }

    #[test]
    fn a_member_with_no_posts_posts() {
        assert_eq!(settled().judge(by_member(&[])), Ok(None));
    }

    #[test]
    fn a_second_post_within_a_minute_is_refused_for_the_rest_of_the_minute() {
        let posted = posts(1, Duration::seconds(20), Duration::ZERO);

        let judged = settled().judge(by_member(&posted));

        assert_eq!(judged, Err(CapReached::PerMinute(Wait::Minutes(1))));
    }

    #[test]
    fn a_post_a_minute_after_the_last_fits() {
        let posted = posts(1, Duration::minutes(1), Duration::ZERO);

        assert_eq!(settled().judge(by_member(&posted)), Ok(None));
    }

    #[test]
    fn a_sixth_post_of_a_day_is_refused_until_the_oldest_leaves_the_day() {
        let posted = posts(5, Duration::hours(1), Duration::hours(2));

        let judged = settled().judge(by_member(&posted));

        // The oldest was posted 9 hours ago, so it leaves the day in 15.
        assert_eq!(judged, Err(CapReached::PerDay(Wait::Hours(15))));
    }

    #[test]
    fn a_fifth_post_of_a_day_fits() {
        let posted = posts(4, Duration::hours(1), Duration::hours(2));

        assert_eq!(settled().judge(by_member(&posted)), Ok(None));
    }

    #[test]
    fn a_post_stops_counting_exactly_a_day_after_it_was_posted() {
        let mut posted = posts(4, Duration::hours(1), Duration::hours(1));
        posted.push(later() - Duration::days(1));

        assert_eq!(settled().judge(by_member(&posted)), Ok(None));
    }

    #[test]
    fn a_third_post_of_a_first_day_is_refused() {
        let posted = posts(2, Duration::minutes(10), Duration::minutes(20));

        let judged = new_member().judge(by_member(&posted));

        // The oldest was posted 30 minutes ago and leaves the day in 23 hours 30, but the
        // first day ends sooner, in 23 hours, and the daily cap after it has room.
        assert_eq!(judged, Err(CapReached::FirstDay(Wait::Hours(23))));
    }

    #[test]
    fn a_first_day_cap_waits_no_longer_than_the_first_day_lasts() {
        let posted = posts(2, Duration::minutes(10), Duration::minutes(20));
        let consented = later() - FIRST_DAY + Duration::minutes(40);

        let judged = PostingCaps::POSTS
            .in_force(consented, later())
            .judge(by_member(&posted));

        assert_eq!(judged, Err(CapReached::FirstDay(Wait::Minutes(40))));
    }

    #[test]
    fn a_first_day_cap_waits_for_the_daily_cap_after_it_when_that_is_full_too() {
        // Five posts in the day, made before the Member consented again to a changed Privacy
        // notice, which started a first day an hour ago.
        let posted = posts(5, Duration::hours(2), Duration::hours(1));
        let consented = later() - Duration::hours(1);

        let judged = PostingCaps::POSTS
            .in_force(consented, later())
            .judge(by_member(&posted));

        // The first day ends in 23 hours, but the oldest of the five leaves the day in 18,
        // and the first day's cap frees in 21: the earliest the Member posts again is in 21.
        assert_eq!(judged, Err(CapReached::FirstDay(Wait::Hours(21))));
    }

    #[test]
    fn the_first_day_ends_exactly_24_hours_after_consenting() {
        let posted = posts(2, Duration::minutes(10), Duration::minutes(20));
        let consented = later() - FIRST_DAY;
        let a_moment_sooner = consented + Duration::SECOND;

        let after = PostingCaps::POSTS.in_force(consented, later());
        let before = PostingCaps::POSTS.in_force(a_moment_sooner, later());

        assert_eq!(after.judge(by_member(&posted)), Ok(None));
        assert!(matches!(
            before.judge(by_member(&posted)),
            Err(CapReached::FirstDay(_))
        ));
    }

    #[test]
    fn of_two_caps_reached_the_one_with_the_longer_wait_is_answered() {
        let mut posted = posts(4, Duration::hours(1), Duration::hours(1));
        posted.push(later() - Duration::seconds(10));

        let judged = settled().judge(by_member(&posted));

        // A day's cap waits 20 hours, the minute's 50 seconds.
        assert_eq!(judged, Err(CapReached::PerDay(Wait::Hours(20))));
    }

    #[test]
    fn the_sixty_first_post_of_an_hour_across_the_site_is_refused() {
        let posted = posts(60, Duration::seconds(30), Duration::seconds(30));

        let judged = settled().judge(across_the_site(&posted));

        // The oldest was posted 30 minutes ago.
        assert_eq!(judged, Err(CapReached::SiteWide(Wait::Minutes(30))));
    }

    #[test]
    fn the_two_hundred_and_first_post_of_a_day_across_the_site_is_refused() {
        let posted = posts(200, Duration::minutes(2), Duration::minutes(6));

        let judged = settled().judge(across_the_site(&posted));

        // The oldest was posted 2 + 199 * 6 minutes ago, 19 hours 56 minutes.
        assert_eq!(judged, Err(CapReached::SiteWide(Wait::Hours(5))));
    }

    #[test]
    fn the_site_wide_cap_wins_over_the_members() {
        let mine = posts(5, Duration::seconds(10), Duration::hours(1));
        let site = posts(60, Duration::seconds(10), Duration::seconds(10));
        let stored = StoredPosts {
            across_the_site: &site,
            by_the_member: &mine,
        };

        let judged = settled().judge(stored);

        assert!(matches!(judged, Err(CapReached::SiteWide(_))), "{judged:?}");
    }

    #[test]
    fn a_site_wide_cap_overshot_waits_for_the_post_that_brings_it_back_under() {
        let mut site = posts(60, Duration::seconds(10), Duration::seconds(10));
        // Two more that other Members landed in the same instant as an earlier one.
        site.extend([later() - Duration::minutes(50); 2]);

        let judged = settled().judge(across_the_site(&site));

        // The two oldest leave in 10 minutes, but 60 stay until the sixtieth newest, posted
        // 10 minutes ago, leaves too.
        assert_eq!(judged, Err(CapReached::SiteWide(Wait::Minutes(50))));
    }

    #[test]
    fn the_post_that_fills_a_site_wide_cap_is_accepted_and_names_it() {
        let hourly = posts(59, Duration::seconds(30), Duration::seconds(30));
        let daily = posts(199, Duration::minutes(2), Duration::minutes(6));

        let [per_hour, per_day] = PostingCaps::POSTS.site_wide().unwrap();
        assert_eq!(
            settled().judge(across_the_site(&hourly)),
            Ok(Some(per_hour))
        );
        assert_eq!(settled().judge(across_the_site(&daily)), Ok(Some(per_day)));
    }

    #[test]
    fn the_post_that_fills_both_site_wide_caps_names_the_daily_one() {
        let mut site = posts(59, Duration::seconds(30), Duration::seconds(30));
        site.extend(posts(140, Duration::hours(2), Duration::minutes(1)));

        let judged = settled().judge(across_the_site(&site));

        assert_eq!(judged, Ok(Some(PostingCaps::POSTS.site_wide().unwrap()[1])));
    }

    #[test]
    fn the_caps_count_nothing_older_than_a_day() {
        assert_eq!(settled().counted_after(), later() - Duration::days(1));
        assert_eq!(new_member().counted_after(), later() - Duration::days(1));
    }

    #[test]
    fn a_wait_under_an_hour_is_rounded_up_to_the_minute() {
        assert_eq!(Wait::rounded_up(Duration::SECOND), Wait::Minutes(1));
        assert_eq!(Wait::rounded_up(Duration::minutes(1)), Wait::Minutes(1));
        assert_eq!(
            Wait::rounded_up(Duration::minutes(1) + Duration::NANOSECOND),
            Wait::Minutes(2)
        );
        assert_eq!(Wait::rounded_up(Duration::minutes(59)), Wait::Minutes(59));
    }

    #[test]
    fn a_wait_of_an_hour_or_more_is_rounded_up_to_the_hour() {
        assert_eq!(
            Wait::rounded_up(Duration::minutes(59) + Duration::SECOND),
            Wait::Hours(1)
        );
        assert_eq!(Wait::rounded_up(Duration::hours(1)), Wait::Hours(1));
        assert_eq!(
            Wait::rounded_up(Duration::hours(1) + Duration::SECOND),
            Wait::Hours(2)
        );
        assert_eq!(
            Wait::rounded_up(Duration::hours(23) + Duration::minutes(30)),
            Wait::Hours(24)
        );
    }

    #[test]
    fn a_wait_of_nothing_is_a_minute() {
        assert_eq!(Wait::rounded_up(Duration::ZERO), Wait::Minutes(1));
    }

    #[test]
    fn a_refusal_carries_its_wait() {
        let wait = Wait::Hours(3);

        for reached in [
            CapReached::SiteWide(wait),
            CapReached::PerMinute(wait),
            CapReached::FirstDay(wait),
            CapReached::PerDay(wait),
        ] {
            assert_eq!(reached.wait(), wait);
        }
    }
}
