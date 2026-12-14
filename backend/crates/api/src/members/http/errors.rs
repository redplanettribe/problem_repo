use domain::members::application::RepositoryError;

use crate::http::error::AppError;

impl From<RepositoryError> for AppError {
    fn from(_: RepositoryError) -> Self {
        Self::Repository
    }
}
