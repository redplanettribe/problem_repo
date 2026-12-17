//! **Reports**: messages from anyone, **Member** or not, telling the **Operator** that a
//! **Problem** or a **Solution** should not be on the site (GLOSSARY.md).

pub mod application;
mod report;
mod report_cap;

pub use report::{Report, ReportError, ReportReason, TypedReport};
pub use report_cap::ReportCap;
