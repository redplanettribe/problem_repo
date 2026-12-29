//! Offset pagination shared by list endpoints: `?page=&perPage=`, answered as
//! `{ items, page, perPage, total }` (backend decision #7). A list whose page size is not the
//! request's to choose, as a thread's, takes only the page, through [`PageRequest::of_size`].

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::http::error::AppError;

const DEFAULT_PER_PAGE: u32 = 20;
const MAX_PER_PAGE: u32 = 100;

/// The raw query string; both parameters are optional and 1-based.
#[derive(Debug, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase")]
#[into_params(parameter_in = Query)]
pub struct PageParams {
    /// The 1-based page number; defaults to 1.
    #[param(minimum = 1)]
    page: Option<u32>,
    /// Items per page; defaults to 20, and values above 100 are capped to 100.
    #[param(minimum = 1)]
    per_page: Option<u32>,
}

/// A validated page request. A `perPage` above [`MAX_PER_PAGE`] in a [`PageParams`] is capped, not
/// rejected.
#[derive(Debug, Clone, Copy)]
pub struct PageRequest {
    pub page: u32,
    pub per_page: u32,
}

impl TryFrom<PageParams> for PageRequest {
    type Error = AppError;

    fn try_from(params: PageParams) -> Result<Self, AppError> {
        let per_page = params.per_page.unwrap_or(DEFAULT_PER_PAGE);
        let request = Self::of_size(params.page, per_page.min(MAX_PER_PAGE))?;
        if per_page == 0 {
            return Err(AppError::BadRequest(
                "perPage must be at least 1".to_owned(),
            ));
        }
        Ok(request)
    }
}

impl PageRequest {
    /// The page numbered `page`, the first when none is asked for, of a list whose pages hold
    /// `per_page` items whatever the request says.
    ///
    /// # Errors
    ///
    /// [`AppError::BadRequest`] when `page` is 0, since the first is 1.
    pub fn of_size(page: Option<u32>, per_page: u32) -> Result<Self, AppError> {
        let page = page.unwrap_or(1);
        if page == 0 {
            return Err(AppError::BadRequest("page must be at least 1".to_owned()));
        }
        Ok(Self { page, per_page })
    }

    pub fn limit(self) -> i64 {
        i64::from(self.per_page)
    }

    pub fn offset(self) -> i64 {
        i64::from(self.page - 1) * i64::from(self.per_page)
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    pub items: Vec<T>,
    pub page: u32,
    /// The page size actually used, after the cap.
    pub per_page: u32,
    /// The number of items across every page.
    pub total: i64,
}

impl<T> Page<T> {
    pub fn new(request: PageRequest, items: Vec<T>, total: i64) -> Self {
        Self {
            items,
            page: request.page,
            per_page: request.per_page,
            total,
        }
    }
}
