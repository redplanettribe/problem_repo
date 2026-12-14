//! How long until one more post or upload fits, as the reads that say a cap is reached send
//! it: the posting form's, the poster's of a **Problem** and the **Member's** own.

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
