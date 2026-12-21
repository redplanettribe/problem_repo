//! **Reports**: messages from anyone, **Member** or not, telling the **Operator** that a
//! **Problem** or a **Solution** should not be on the site (GLOSSARY.md). Both kinds share all of
//! it but the route, which hangs from the post. It copies the shape of `members/` for its write: a
//! handler calls a use case of the `domain` crate with an adapter from `infrastructure`.

mod cleanup;
mod http;
mod infrastructure;
mod operator;

pub use cleanup::clean_up;
pub use http::{routes, solution_routes};
pub use infrastructure::PgReportRepository;
pub use operator::{ListReportsError, list_reports, report_list_since};
