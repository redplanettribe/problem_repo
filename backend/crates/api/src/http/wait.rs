//! How long until one more post, upload or check fits: as the reads that say a cap is reached
//! send it, the posting form's, the poster's of a **Problem** and the **Member's** own; and as
//! the `303` of a form a cap refused carries it.

use domain::problems::Wait;
use serde::Serialize;
use utoipa::ToSchema;

/// A wait rounded up, as the site tells it: in minutes under an hour, from 1 to 59, and in
/// hours otherwise.
// Named `Wait` in the API contract.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = Wait)]
pub enum WaitResponse {
    /// From 1 to 59 minutes.
    Minutes(u32),
    /// 1 hour or more.
    Hours(u32),
}

impl From<Wait> for WaitResponse {
    fn from(wait: Wait) -> Self {
        match wait {
            Wait::Minutes(minutes) => Self::Minutes(minutes),
            Wait::Hours(hours) => Self::Hours(hours),
        }
    }
}

/// `wait` as the query string of a refusal's page carries it: `minutos=<n>` under an hour and
/// `horas=<n>` otherwise.
pub fn wait_in_query(wait: Wait) -> String {
    match wait {
        Wait::Minutes(minutes) => minutes_in_query(minutes.into()),
        Wait::Hours(hours) => format!("horas={hours}"),
    }
}

/// A wait the page always says in minutes, however long, as the login page does.
pub fn minutes_in_query(minutes: i64) -> String {
    format!("minutos={minutes}")
}
