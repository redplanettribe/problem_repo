use time::{Duration, OffsetDateTime};

/// A cap on how many **Reports** are received within a rolling window (spec #202), counted
/// from the stored **Reports** as ADR 0015 counts sent **Login codes**.
///
/// Anyone can send a **Report**, and each stored one is emailed to the **Operator**, so a
/// script could flood their mailbox and spend the sending account's reputation. A client over
/// its cap is refused and nothing is stored; once the whole site is over its cap, **Reports**
/// are still stored but no longer emailed until the window rolls over. The caps are constants,
/// not configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportCap {
    limit: u32,
    window: Duration,
}

impl ReportCap {
    /// The caps on the **Reports** one client sends: 3 an hour and 10 a day.
    pub const PER_CLIENT: [Self; 2] = [
        Self::new(3, Duration::hours(1)),
        Self::new(10, Duration::days(1)),
    ];

    /// The caps on the **Reports** the whole site stores before it stops emailing them: 30 an
    /// hour and 100 a day. Every stored **Report** counts, emailed or not.
    pub const SITE_WIDE: [Self; 2] = [
        Self::new(30, Duration::hours(1)),
        Self::new(100, Duration::days(1)),
    ];

    const fn new(limit: u32, window: Duration) -> Self {
        Self { limit, window }
    }

    /// How many **Reports** the cap allows within the window.
    #[must_use]
    pub const fn limit(&self) -> u32 {
        self.limit
    }

    /// How long the rolling window is.
    #[must_use]
    pub const fn window(&self) -> Duration {
        self.window
    }

    /// The moment the window that ends at `now` started. A **Report** received at or before it
    /// no longer counts.
    #[must_use]
    pub fn window_start(&self, now: OffsetDateTime) -> OffsetDateTime {
        now - self.window
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn caps(caps: &[ReportCap]) -> Vec<(u32, Duration)> {
        caps.iter().map(|cap| (cap.limit(), cap.window())).collect()
    }

    #[test]
    fn a_client_sends_3_reports_an_hour_and_10_a_day() {
        assert_eq!(
            caps(&ReportCap::PER_CLIENT),
            [
                (3, Duration::seconds(3_600)),
                (10, Duration::seconds(86_400)),
            ]
        );
    }

    #[test]
    fn the_site_emails_30_reports_an_hour_and_100_a_day() {
        assert_eq!(
            caps(&ReportCap::SITE_WIDE),
            [
                (30, Duration::seconds(3_600)),
                (100, Duration::seconds(86_400)),
            ]
        );
    }

    #[test]
    fn the_window_ends_now_and_starts_one_window_back() {
        let [hourly, daily] = ReportCap::PER_CLIENT;

        assert_eq!(hourly.window_start(NOW), NOW - Duration::hours(1));
        assert_eq!(daily.window_start(NOW), NOW - Duration::hours(24));
    }
}
