use domain::members::application::RepositoryError;

use crate::http::error::AppError;
use crate::members::infrastructure::NoRandomness;

impl From<RepositoryError> for AppError {
    fn from(_: RepositoryError) -> Self {
        Self::Repository
    }
}

impl From<NoRandomness> for AppError {
    fn from(_: NoRandomness) -> Self {
        Self::NoRandomness
    }
}
