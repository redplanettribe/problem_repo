use uuid::Uuid;

use crate::problems::PostId;

/// What a **Report** is about. A **Comment** is not a **Post** (GLOSSARY.md), so it stands beside
/// the two kinds of one and is not a third.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportSubject {
    /// A **Problem** or a **Solution**.
    Post(PostId),
    /// The **Comment** with this id, a **Reply** or not.
    Comment(Uuid),
}

/// What a **Report** is about, as sending one needs it: to store the **Report**, and to name its
/// subject to the **Operator**. It holds nothing of what the subject says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reported {
    /// A **Problem** or a **Solution**.
    Post(ReportedPost),
    /// A **Comment**, a **Reply** or not.
    Comment(ReportedComment),
}

/// A **Post** of either kind that somebody reports, or whose **Comment** they do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedPost {
    pub id: PostId,
    /// Its public number among the posts of its kind (ADR 0018).
    pub number: i64,
    /// The absolute address of its page on the site.
    pub address: String,
}

/// A **Comment** that somebody reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedComment {
    pub id: Uuid,
    /// Its public number, one sequence for the whole site (ADR 0029).
    pub number: i64,
    /// The absolute address that redirects to where it is read, which keeps working when its page
    /// changes (ADR 0029).
    pub address: String,
    /// The **Post** it is under.
    pub post: ReportedPost,
}

impl Reported {
    /// What the **Report** keeps of it.
    #[must_use]
    pub const fn subject(&self) -> ReportSubject {
        match self {
            Self::Post(post) => ReportSubject::Post(post.id),
            Self::Comment(comment) => ReportSubject::Comment(comment.id),
        }
    }

    /// Its public number: a **Post's** among those of its kind, a **Comment's** across the site.
    #[must_use]
    pub const fn number(&self) -> i64 {
        match self {
            Self::Post(post) => post.number,
            Self::Comment(comment) => comment.number,
        }
    }

    /// What it is, in one word for a log line.
    #[must_use]
    pub const fn kind_name(&self) -> &'static str {
        match self {
            Self::Post(post) => post.id.kind.name(),
            Self::Comment(_) => "comment",
        }
    }
}
