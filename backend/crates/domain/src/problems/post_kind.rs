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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_is_stored_by_the_name_the_schema_knows() {
        assert_eq!(PostKind::Problem.name(), "problem");
        assert_eq!(PostKind::Solution.name(), "solution");
    }
}
