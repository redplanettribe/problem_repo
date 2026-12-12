use time::OffsetDateTime;

use crate::members::MemberId;
use crate::members::application::RepositoryError;
use crate::problems::{Hiding, Problem};

/// Whether a stored **Problem** is in view or **Hidden**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemState {
    /// Anyone may see it.
    Shown,
    /// A maintainer took it out of view, as recorded.
    Hidden(Hiding),
}

/// What became of a **Problem** handed to [`ProblemRepository::post`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posting {
    /// It was stored, posted by the **Member**, and given this public number (ADR 0018).
    Posted(i64),
    /// Nothing was stored: the **Member** already posted a **Problem** with the same title and
    /// description, as stored, that is still on the site.
    AlreadyPosted(EarlierProblem),
    /// Nothing was stored: no **Member** has the id, as when they left the site a moment ago.
    NoMember,
}

/// The **Problem** a **Member** already posted with the same title and description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EarlierProblem {
    /// Its public number (ADR 0018).
    pub number: i64,
    /// When it was posted.
    pub posted_at: OffsetDateTime,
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

    /// Stores `problem` as posted by the **Member** `posted_by`, unless they already posted
    /// one with the same title and description that is still on the site, a **Hidden** one
    /// included; the **Place** is not compared. When there are several, the latest is
    /// answered.
    ///
    /// The check and the insert are one step, serialised per **Member**, so two posts of the
    /// same **Problem** at once store one. A posting cap, counted from the posts (ADR 0019),
    /// belongs in this same step, since it too must see every post the Member landed before.
    async fn post(
        &self,
        problem: &Problem,
        posted_by: MemberId,
    ) -> Result<Posting, RepositoryError>;
}
