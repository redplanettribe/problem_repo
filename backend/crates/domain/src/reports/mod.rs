//! **Reports**: messages from anyone, **Member** or not, telling the **Operator** that a
//! **Problem**, a **Solution** or a **Comment** should not be on the site (GLOSSARY.md).

pub mod application;
mod report;
mod report_cap;
mod subject;

pub use report::{Report, ReportError, ReportReason, TypedReport};
pub use report_cap::ReportCap;
pub use subject::{ReportSubject, Reported, ReportedComment, ReportedPost};
