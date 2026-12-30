//! The orders a thread reads in (ADR 0029).

/// The order of the places directly under a **Post**. The **Replies** under each read oldest first in
/// either, whatever their **Votes**.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThreadOrder {
    /// Most **Votes** first, equal counts oldest first. The **Votes** that count are those everyone
    /// sees on a place, so a placeholder and a **Hidden** **Comment** count as having none, to its own
    /// **Member** too.
    #[default]
    MostVoted,
    /// Newest first.
    Newest,
}

impl ThreadOrder {
    /// The order's name, as an address and a form carry it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::MostVoted => "votos",
            Self::Newest => "recientes",
        }
    }

    /// The order named `name`, or the default when it names none.
    #[must_use]
    pub fn named(name: &str) -> Self {
        [Self::MostVoted, Self::Newest]
            .into_iter()
            .find(|order| order.name() == name)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_order_is_read_from_the_name_it_is_written_with() {
        for (order, name) in [
            (ThreadOrder::MostVoted, "votos"),
            (ThreadOrder::Newest, "recientes"),
        ] {
            assert_eq!(order.name(), name);
            assert_eq!(ThreadOrder::named(name), order);
        }
    }

    #[test]
    fn anything_else_is_most_voted_first() {
        assert_eq!(ThreadOrder::default(), ThreadOrder::MostVoted);
        for other in ["", "antiguos", "Recientes", " recientes", "newest"] {
            assert_eq!(ThreadOrder::named(other), ThreadOrder::MostVoted, "{other}");
        }
    }
}
