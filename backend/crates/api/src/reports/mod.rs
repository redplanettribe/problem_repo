//! **Reports**: messages from anyone, **Member** or not, telling the **Operator** that a
//! **Problem**, a **Solution** or a **Comment** should not be on the site (GLOSSARY.md). The three
//! share all of it but the route, which hangs from what is reported. It copies the shape of `members/` for its write: a
//! handler calls a use case of the `domain` crate with an adapter from `infrastructure`.

mod cleanup;
mod http;
mod infrastructure;
mod operator;
mod post_page;

pub use cleanup::clean_up;
pub use http::{comment_routes, routes, solution_routes};
pub use infrastructure::PgReportRepository;
pub use operator::{ListReportsError, list_reports, report_list_since};
