use uuid::Uuid;

/// Which kind of post something is about. Each kind is numbered by itself (ADR 0018), so a
/// number names a post only beside its kind, and each is counted apart by the posting caps
/// (ADR 0019).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PostKind {
    /// A **Problem**.
    Problem,
    /// A **Solution**.
    Solution,
}

impl PostKind {
    /// The kind's name, as it is stored.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Problem => "problem",
            Self::Solution => "solution",
        }
    }

    /// The kind's name as the glossary writes it, for what a maintainer reads.
    #[must_use]
    pub const fn term(self) -> &'static str {
        match self {
            Self::Problem => "Problem",
            Self::Solution => "Solution",
        }
    }
}

/// Which post something is about, of whichever kind: what a feature that hangs from a post, as a
/// **Report** does, keeps of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostId {
    pub kind: PostKind,
    /// Its id among the posts of its kind.
    pub id: Uuid,
}

impl PostId {
    /// The **Problem** with the id `id`.
    #[must_use]
    pub const fn problem(id: Uuid) -> Self {
        Self {
            kind: PostKind::Problem,
            id,
        }
    }

    /// The **Solution** with the id `id`.
    #[must_use]
    pub const fn solution(id: Uuid) -> Self {
        Self {
            kind: PostKind::Solution,
            id,
        }
    }
}

/// Which post an address or a maintainer's command names, of whichever kind: its kind and the
/// public number that kind gave it (ADR 0018). A feature that hangs from a post by its address,
/// as an **Image** does, takes one, and so do `PostRepository` and the `hide` and `unhide`
/// commands, for the post itself: the one to hide or to show again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostNumber {
    pub kind: PostKind,
    /// Its public number among the posts of its kind.
    pub number: i64,
}

impl PostNumber {
    /// The **Problem** numbered `number`.
    #[must_use]
    pub const fn problem(number: i64) -> Self {
        Self {
            kind: PostKind::Problem,
            number,
        }
    }

    /// The **Solution** numbered `number`.
    #[must_use]
    pub const fn solution(number: i64) -> Self {
        Self {
            kind: PostKind::Solution,
            number,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_stored_by_the_name_the_schema_knows() {
        assert_eq!(PostKind::Problem.name(), "problem");
        assert_eq!(PostKind::Solution.name(), "solution");
    }

    #[test]
    fn each_kind_is_said_by_the_term_the_glossary_gives_it() {
        assert_eq!(PostKind::Problem.term(), "Problem");
        assert_eq!(PostKind::Solution.term(), "Solution");
    }
}
