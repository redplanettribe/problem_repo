//! The use cases of the Reports feature and the ports they need.
//!
//! A use case is a function generic over its ports that is handed the current time, so it
//! knows nothing of cookies, HTTP or the clock.

#[cfg(test)]
pub(crate) mod fakes;
mod forget_old_reports;
mod ports;
mod send_report;

pub use forget_old_reports::forget_old_reports;
pub use ports::{ReportRepository, ReportsCounted};
pub use send_report::{
    REPEAT_WINDOW, ReportReceived, ReportedProblem, SendReportError, send_report,
};
