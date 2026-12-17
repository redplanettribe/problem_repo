use time::Duration;

/// How long the same thing a **Member** sends again is taken for the same form sent twice, as by
/// a second click on a slow connection (ADR 0019): a **Problem** posted again, the **Repository**
/// of a **Solution** posted again for the same **Problem**, or the statement that a **Solution**
/// addresses a **Problem** said again. Within it, each is answered as a success that leads to the
/// first; later, it is refused.
pub const REPEAT_WINDOW: Duration = Duration::minutes(10);
