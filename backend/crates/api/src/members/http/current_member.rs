use axum::extract::{FromRequestParts, OptionalFromRequestParts};
use axum::http::request::Parts;
use domain::members::Member;
use domain::members::application::authenticate;
use time::OffsetDateTime;

use super::session_cookie::session_token;
use crate::app::AppState;
use crate::http::error::AppError;
use crate::members::infrastructure::PgSessionRepository;

/// The **Member** who made the request: the one their session cookie logs in.
///
/// A handler that needs a **Member** takes `CurrentMember` and is answered `401` for it when
/// nobody is logged in; a handler that only greets, a form route that must answer a
/// logged-out browser with a redirect and not a raw `401`, or a read whose answer depends on
/// who is asking, as reading one **Problem** shows a **Hidden** one to the **Member** it is
/// **posted by**, takes `Option<CurrentMember>`.
/// Either way the request counts as the **Member**'s activity (ADR 0011).
#[derive(Debug, Clone)]
pub struct CurrentMember(pub Member);

/// The **Member** the request's session cookie logs in right now, if it logs anyone in.
async fn logged_in_member(parts: &Parts, state: &AppState) -> Result<Option<Member>, AppError> {
    let Some(token) = session_token(&parts.headers) else {
        return Ok(None);
    };
    let sessions = PgSessionRepository::new(&state.pool);
    let member = authenticate(&sessions, token.hash(), OffsetDateTime::now_utc()).await?;
    Ok(member)
}

impl FromRequestParts<AppState> for CurrentMember {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        logged_in_member(parts, state)
            .await?
            .map(Self)
            .ok_or(AppError::Unauthorized)
    }
}

impl OptionalFromRequestParts<AppState> for CurrentMember {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, AppError> {
        Ok(logged_in_member(parts, state).await?.map(Self))
    }
}
