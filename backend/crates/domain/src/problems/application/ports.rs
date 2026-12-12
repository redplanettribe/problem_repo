use crate::members::application::RepositoryError;
use crate::problems::Hiding;

/// Whether a stored **Problem** is in view or **Hidden**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemState {
    /// Anyone may see it.
    Shown,
    /// A maintainer took it out of view, as recorded.
    Hidden(Hiding),
}

/// Where **Problems** are kept. A **Problem** is named by its public number (ADR 0018), as
/// the Operator names one.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait ProblemRepository {
    /// The state of the **Problem** numbered `number`, or `None` when no **Problem** has it.
    async fn state(&self, number: i64) -> Result<Option<ProblemState>, RepositoryError>;

    /// Records `hiding` on the **Problem** numbered `number` unless it is already **Hidden**,
    /// and answers whether it did. The check and the write are one step, so two hides at once
    /// cannot both record.
    async fn hide(&self, number: i64, hiding: &Hiding) -> Result<bool, RepositoryError>;

    /// Clears what was recorded when the **Problem** numbered `number` was hidden, if it is
    /// **Hidden**, and answers whether it did.
    async fn unhide(&self, number: i64) -> Result<bool, RepositoryError>;
}
