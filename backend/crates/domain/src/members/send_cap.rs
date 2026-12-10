use time::{Duration, OffsetDateTime};

/// A cap on how many **Login codes** are sent within a rolling window (ADR 0015).
///
/// Sending is open to anyone and spends money and the sending reputation of the AWS account,
/// so it is capped per address, per client and across the whole site. The caps are the same
/// for every address, so being capped never reveals whether one belongs to a **Member**. They
/// are constants, not configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendCap {
    limit: u32,
    window: Duration,
}

impl SendCap {
    /// The caps on the codes sent to one address: 1 a minute, 5 an hour and 10 a day.
    pub const PER_ADDRESS: [Self; 3] = [
        Self::new(1, Duration::minutes(1)),
        Self::new(5, Duration::hours(1)),
        Self::new(10, Duration::days(1)),
    ];

    /// The caps on the codes one client is sent: 20 an hour and 50 a day.
    pub const PER_CLIENT: [Self; 2] = [
        Self::new(20, Duration::hours(1)),
        Self::new(50, Duration::days(1)),
    ];

    /// The caps on the codes the whole site sends: 300 an hour and 1,000 a day.
    pub const SITE_WIDE: [Self; 2] = [
        Self::new(300, Duration::hours(1)),
        Self::new(1_000, Duration::days(1)),
    ];

    /// The longest window any cap counts over, which is how long the record of a sent code is
    /// kept.
    pub const LONGEST_WINDOW: Duration = Duration::days(1);

    const fn new(limit: u32, window: Duration) -> Self {
        Self { limit, window }
    }

    /// How many codes may be sent within the window.
    #[must_use]
    pub const fn limit(&self) -> u32 {
        self.limit
    }

    /// The moment the window that ends at `now` started. A code sent at or before it no longer
    /// counts.
    #[must_use]
    pub fn window_start(&self, now: OffsetDateTime) -> OffsetDateTime {
        now - self.window
    }

    /// How long from `now` until another code may be sent, given when the code that filled the
    /// cap was sent: the one that is [`limit`](Self::limit) codes back, counting from the
    /// latest, within the window.
    #[must_use]
    pub fn wait(&self, filled_at: OffsetDateTime, now: OffsetDateTime) -> Duration {
        filled_at + self.window - now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn caps(caps: &[SendCap]) -> Vec<(u32, Duration)> {
        caps.iter().map(|cap| (cap.limit, cap.window)).collect()
    }

    #[test]
    fn an_address_is_sent_1_code_a_minute_5_an_hour_and_10_a_day() {
        assert_eq!(
            caps(&SendCap::PER_ADDRESS),
            [
                (1, Duration::seconds(60)),
                (5, Duration::seconds(3_600)),
                (10, Duration::seconds(86_400)),
            ]
        );
    }

    #[test]
    fn a_client_is_sent_20_codes_an_hour_and_50_a_day() {
        assert_eq!(
            caps(&SendCap::PER_CLIENT),
            [
                (20, Duration::seconds(3_600)),
                (50, Duration::seconds(86_400))
            ]
        );
    }

    #[test]
    fn the_site_sends_300_codes_an_hour_and_1000_a_day() {
        assert_eq!(
            caps(&SendCap::SITE_WIDE),
            [
                (300, Duration::seconds(3_600)),
                (1_000, Duration::seconds(86_400)),
            ]
        );
    }

    #[test]
    fn no_cap_counts_further_back_than_the_record_of_a_sent_code_is_kept() {
        let every_cap = [
            &SendCap::PER_ADDRESS[..],
            &SendCap::PER_CLIENT[..],
            &SendCap::SITE_WIDE[..],
        ]
        .concat();

        let longest = every_cap.iter().map(|cap| cap.window).max();

        assert_eq!(longest, Some(SendCap::LONGEST_WINDOW));
    }

    #[test]
    fn the_wait_ends_when_the_code_that_filled_the_cap_leaves_the_window() {
        let hourly = SendCap::new(5, Duration::hours(1));

        let wait = hourly.wait(NOW - Duration::minutes(48), NOW);

        assert_eq!(wait, Duration::minutes(12));
        assert_eq!(hourly.window_start(NOW), NOW - Duration::hours(1));
    }
}
