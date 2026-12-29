use time::{Duration, OffsetDateTime};

use crate::members::EmailAddress;
use crate::reports::ReportSubject;

/// Why a person tells the **Operator** a post or a **Comment** should not be on the site: one
/// of four fixed reasons, the same four a maintainer gives when making one **Hidden** (spec #202).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReportReason {
    /// "Contiene datos personales míos o de otra persona": the one reason with a legal clock.
    PersonalData,
    /// "Es spam o publicidad".
    SpamOrAdvertising,
    /// "Es ofensivo o ilegal".
    OffensiveOrIllegal,
    /// "Otro".
    Other,
}

impl ReportReason {
    /// Every reason, in the order the form lists them.
    pub const ALL: [Self; 4] = [
        Self::PersonalData,
        Self::SpamOrAdvertising,
        Self::OffensiveOrIllegal,
        Self::Other,
    ];

    /// The reason's name, as the form posts it, as it is stored and as the Operator's
    /// commands take it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::PersonalData => "personal-data",
            Self::SpamOrAdvertising => "spam",
            Self::OffensiveOrIllegal => "offensive-or-illegal",
            Self::Other => "other",
        }
    }

    /// The reason called `name`, or `None` when no reason is.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|reason| reason.name() == name)
    }
}

/// A rule of the **Report** entity that was broken. Nothing was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReportError {
    /// None of the four reasons was picked.
    #[error("a Report must give one of the four reasons")]
    NoReason,
    /// The text is longer than [`Report::MAX_TEXT_CHARACTERS`].
    #[error("a Report's text must be at most 1,000 characters")]
    TextTooLong,
    /// Something was typed as the reply address that is not an email address.
    #[error("a Report's reply address must be an email address or nothing")]
    InvalidReplyAddress,
}

/// What a person filled in on the **Report** form, as they typed it.
#[derive(Debug, Clone, Copy)]
pub struct TypedReport<'a> {
    /// The name of the reason picked; empty when none was.
    pub reason: &'a str,
    /// The explanation, which may be empty.
    pub text: &'a str,
    /// The address to reply to, which may be empty.
    pub reply_address: &'a str,
}

/// A message from anyone, **Member** or not, telling the **Operator** that a **Problem**, a
/// **Solution** or a **Comment** should not be on the site (GLOSSARY.md).
///
/// It holds nothing that identifies a logged-in reporter: only what they typed and the client
/// it came from, which is cleared after [`Report::CLIENT_LIFETIME`]; the **Report** itself is
/// deleted after a year (spec #202).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    subject: ReportSubject,
    reason: ReportReason,
    text: String,
    reply_address: Option<EmailAddress>,
    client: Option<String>,
    received_at: OffsetDateTime,
}

impl Report {
    /// How long a **Report** keeps its client: 24 hours, the longest window anything counts it
    /// in (the 24-hour repeat and the client's daily cap). Once it has passed, the client is of
    /// no use to the site, so the Privacy notice promises it is cleared.
    pub const CLIENT_LIFETIME: Duration = Duration::hours(24);

    /// The moment a calendar year before `now`. A **Report** received at or before it has been
    /// kept a year, which is as long as one is kept, so what a person wrote is not kept for
    /// ever. On the 29th of February it is the 28th of the year before.
    #[must_use]
    pub fn a_year_before(now: OffsetDateTime) -> OffsetDateTime {
        let a_year_before = now.replace_year(now.year() - 1);
        a_year_before.unwrap_or_else(|_| {
            (now - Duration::DAY)
                .replace_year(now.year() - 1)
                .unwrap_or(now - Duration::days(365))
        })
    }

    /// The most characters a **Report's** text may have, counted after trimming.
    pub const MAX_TEXT_CHARACTERS: usize = 1_000;

    /// The **Report** `typed` about `subject`, received at `received_at` from `client`, named as the
    /// API groups clients (ADR 0015).
    ///
    /// The text is kept trimmed, and an address left blank is no address.
    ///
    /// # Errors
    ///
    /// [`ReportError`] names the first rule `typed` breaks, in the order of the form's fields:
    /// the reason, the text, then the reply address.
    pub fn new(
        subject: ReportSubject,
        typed: TypedReport<'_>,
        client: String,
        received_at: OffsetDateTime,
    ) -> Result<Self, ReportError> {
        let reason = ReportReason::from_name(typed.reason).ok_or(ReportError::NoReason)?;
        let text = typed.text.trim();
        if text.chars().count() > Self::MAX_TEXT_CHARACTERS {
            return Err(ReportError::TextTooLong);
        }
        let reply_address = reply_address(typed.reply_address)?;
        Ok(Self {
            subject,
            reason,
            text: text.to_owned(),
            reply_address,
            client: Some(client),
            received_at,
        })
    }

    /// The same **Report** once its client has been cleared.
    #[must_use]
    pub fn without_client(self) -> Self {
        Self {
            client: None,
            ..self
        }
    }

    /// The **Problem**, the **Solution** or the **Comment** the **Report** is about.
    #[must_use]
    pub const fn subject(&self) -> ReportSubject {
        self.subject
    }

    /// Why its subject should not be on the site.
    #[must_use]
    pub const fn reason(&self) -> ReportReason {
        self.reason
    }

    /// What the person explained; it may be empty.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where the **Operator** may reply, when the person gave an address.
    #[must_use]
    pub const fn reply_address(&self) -> Option<&EmailAddress> {
        self.reply_address.as_ref()
    }

    /// The client the **Report** came from: an IPv4 address or the /64 of an IPv6 address, or
    /// `None` once it has been cleared.
    #[must_use]
    pub fn client(&self) -> Option<&str> {
        self.client.as_deref()
    }

    /// When the site received the **Report**.
    #[must_use]
    pub const fn received_at(&self) -> OffsetDateTime {
        self.received_at
    }
}

fn reply_address(typed: &str) -> Result<Option<EmailAddress>, ReportError> {
    if typed.trim().is_empty() {
        return Ok(None);
    }
    EmailAddress::new(typed)
        .map(Some)
        .map_err(|_| ReportError::InvalidReplyAddress)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use time::{Date, Month, Time};
    use uuid::Uuid;

    use super::*;
    use crate::problems::PostId;

    const PROBLEM: ReportSubject = ReportSubject::Post(PostId::problem(Uuid::from_u128(
        0x0193_a5c0_0000_7000_8000_0000_0000_0001,
    )));
    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    fn report(reason: &str, text: &str, reply_address: &str) -> Result<Report, ReportError> {
        let typed = TypedReport {
            reason,
            text,
            reply_address,
        };
        Report::new(PROBLEM, typed, "203.0.113.7".to_owned(), NOW)
    }

    #[test]
    fn each_of_the_four_reasons_is_one_a_report_can_give() {
        for (name, reason) in [
            ("personal-data", ReportReason::PersonalData),
            ("spam", ReportReason::SpamOrAdvertising),
            ("offensive-or-illegal", ReportReason::OffensiveOrIllegal),
            ("other", ReportReason::Other),
        ] {
            assert_eq!(report(name, "", "").unwrap().reason(), reason, "{name}");
            assert_eq!(reason.name(), name);
        }
    }

    #[test]
    fn a_report_with_no_reason_or_another_one_is_refused() {
        for name in ["", " ", "Spam", "spam ", "personal_data", "abuse"] {
            assert_eq!(report(name, "", ""), Err(ReportError::NoReason), "{name:?}");
        }
    }

    #[test]
    fn a_text_of_1000_characters_is_kept() {
        let text = "ñ".repeat(1_000);

        assert_eq!(report("spam", &text, "").unwrap().text(), text);
    }

    #[test]
    fn a_text_of_1001_characters_is_refused() {
        assert_eq!(
            report("spam", &"ñ".repeat(1_001), ""),
            Err(ReportError::TextTooLong)
        );
    }

    #[test]
    fn the_text_is_kept_trimmed_and_counted_after_trimming() {
        let text = format!("  {}\n", "a".repeat(1_000));

        assert_eq!(report("spam", &text, "").unwrap().text(), "a".repeat(1_000));
    }

    #[test]
    fn a_reply_address_that_is_one_is_kept_as_an_email_address() {
        let report = report("other", "", " Ana@Correo.com ").unwrap();

        assert_eq!(
            report.reply_address(),
            Some(&EmailAddress::new("ana@correo.com").unwrap())
        );
    }

    #[test]
    fn a_report_with_no_reply_address_has_none() {
        for typed in ["", "   "] {
            assert_eq!(report("other", "", typed).unwrap().reply_address(), None);
        }
    }

    #[test]
    fn a_reply_address_that_is_not_one_is_refused() {
        assert_eq!(
            report("other", "", "ana@correo"),
            Err(ReportError::InvalidReplyAddress)
        );
    }

    #[test]
    fn the_first_rule_broken_in_the_order_of_the_form_is_named() {
        let too_long = "a".repeat(1_001);

        assert_eq!(report("", &too_long, "ana"), Err(ReportError::NoReason));
        assert_eq!(
            report("spam", &too_long, "ana"),
            Err(ReportError::TextTooLong)
        );
    }

    #[test]
    fn a_report_keeps_its_subject_client_and_time() {
        let report = report("spam", "", "").unwrap();

        assert_eq!(report.subject(), PROBLEM);
        assert_eq!(report.client(), Some("203.0.113.7"));
        assert_eq!(report.received_at(), NOW);
    }

    #[test]
    fn a_report_whose_client_is_cleared_keeps_everything_else() {
        let report = report("spam", "Es publicidad.", "ana@correo.com").unwrap();

        let cleared = report.clone().without_client();

        assert_eq!(cleared.client(), None);
        assert_eq!(cleared.reason(), report.reason());
        assert_eq!(cleared.text(), report.text());
        assert_eq!(cleared.reply_address(), report.reply_address());
        assert_eq!(cleared.received_at(), report.received_at());
    }

    #[test]
    fn a_year_before_is_the_same_day_and_time_of_the_year_before() {
        let now = OffsetDateTime::new_utc(
            Date::from_calendar_date(2026, Month::December, 12).unwrap(),
            Time::from_hms(10, 15, 0).unwrap(),
        );
        let leap_year = now.replace_year(2028).unwrap();

        assert_eq!(Report::a_year_before(now), now.replace_year(2025).unwrap());
        assert_eq!(
            Report::a_year_before(leap_year),
            leap_year.replace_year(2027).unwrap()
        );
    }

    #[test]
    fn a_year_before_the_29th_of_february_is_the_28th() {
        let leap_day = Date::from_calendar_date(2028, Month::February, 29).unwrap();
        let now = OffsetDateTime::new_utc(leap_day, Time::MIDNIGHT);

        let a_year_before = Report::a_year_before(now);

        assert_eq!(
            a_year_before.date(),
            Date::from_calendar_date(2027, Month::February, 28).unwrap()
        );
        assert_eq!(a_year_before.time(), Time::MIDNIGHT);
    }
}
