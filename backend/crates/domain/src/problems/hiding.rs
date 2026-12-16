use time::OffsetDateTime;

use crate::reports::ReportReason;

/// What a maintainer recorded when they made a post of either kind, a **Problem** or a
/// **Solution**, **Hidden** (spec #202, spec #333): when, the
/// reason, one of the four a **Report** gives, and a note for maintainers, which the poster
/// never sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hiding {
    reason: ReportReason,
    note: Option<String>,
    hidden_at: OffsetDateTime,
}

impl Hiding {
    /// A post is made **Hidden** at `hidden_at` for `reason`, with `note`.
    ///
    /// The note is kept trimmed, and a blank one is no note.
    #[must_use]
    pub fn new(reason: ReportReason, note: &str, hidden_at: OffsetDateTime) -> Self {
        let note = note.trim();
        Self {
            reason,
            note: (!note.is_empty()).then(|| note.to_owned()),
            hidden_at,
        }
    }

    /// Rebuilds a **Hiding** an adapter read from storage, without applying any rule.
    #[must_use]
    pub const fn from_storage(
        reason: ReportReason,
        note: Option<String>,
        hidden_at: OffsetDateTime,
    ) -> Self {
        Self {
            reason,
            note,
            hidden_at,
        }
    }

    /// Why the post was hidden.
    #[must_use]
    pub const fn reason(&self) -> ReportReason {
        self.reason
    }

    /// What the maintainer noted for other maintainers, if anything.
    #[must_use]
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// When the post was hidden.
    #[must_use]
    pub const fn hidden_at(&self) -> OffsetDateTime {
        self.hidden_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;

    #[test]
    fn a_hiding_keeps_its_reason_note_and_moment() {
        let hiding = Hiding::new(ReportReason::PersonalData, "Names a neighbour", NOW);

        assert_eq!(hiding.reason(), ReportReason::PersonalData);
        assert_eq!(hiding.note(), Some("Names a neighbour"));
        assert_eq!(hiding.hidden_at(), NOW);
    }

    #[test]
    fn a_hidings_note_is_kept_trimmed() {
        let hiding = Hiding::new(
            ReportReason::SpamOrAdvertising,
            "  Third ad this week \n",
            NOW,
        );

        assert_eq!(hiding.note(), Some("Third ad this week"));
    }

    #[test]
    fn a_blank_note_is_no_note() {
        for blank in ["", "   ", "\n\t"] {
            let hiding = Hiding::new(ReportReason::Other, blank, NOW);

            assert_eq!(hiding.note(), None, "{blank:?}");
        }
    }
}
