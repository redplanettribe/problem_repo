use time::Duration;

/// How long after a **Member** posts a **Problem** the same one posted again is taken for the
/// same form sent twice, as by a second click on a slow connection, and answered as a success
/// that leads to the first (ADR 0019). Later, it is refused as a duplicate.
pub const REPEAT_WINDOW: Duration = Duration::minutes(10);
