use serde::Deserialize;
use utoipa::IntoParams;

/// Which page of a thread is asked for. How many **Comments** it holds is not the request's to say.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ThreadPageParams {
    /// The 1-based page number; defaults to 1.
    #[param(minimum = 1)]
    pub page: Option<u32>,
}
