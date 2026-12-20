//! **Problems**: posting, editing, removing and voting on one as a **Member**, and hiding one as a
//! maintainer.

use api::{ProblemToHide, hide_problem_by_number};
use axum::http::StatusCode;
use serde_json::Value;
use sqlx::PgPool;

use super::{LoggedIn, OnTheSite, TestResponse, press, read};

/// What `backend problem hide --number 1 --reason personal-data` runs.
pub async fn hide_the_first(pool: &PgPool) {
    let problem = ProblemToHide::read("1", "personal-data", None).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
}

/// `member`'s browser on the site posting the form at `/publicar` with `body`, as the browser
/// writes it.
pub async fn post_problem_as(on: &impl OnTheSite, member: &LoggedIn, body: &str) -> TestResponse {
    press(on, "/api/v1/problems", body, Some(&member.cookie)).await
}

/// `member`'s browser on the site saving the edit form of the **Problem** numbered `number`
/// with `body`, as the browser writes it.
pub async fn edit_problem_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{number}/edit");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` presses "Sí, eliminar" on the **Problem** numbered `number`.
pub async fn remove_problem_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{number}/remove");
    press(on, &uri, "", Some(&member.cookie)).await
}

/// `member` presses the **Vote** pill of the **Problem** numbered `number`, with `body` as the
/// form writes it, such as `desde=lista` from the list or nothing from its page.
pub async fn vote_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{number}/vote");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// `member` presses the pill again to withdraw their **Vote** on the **Problem** numbered
/// `number`, with `body` as [`vote_as`] takes it.
pub async fn withdraw_vote_as(
    on: &impl OnTheSite,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let uri = format!("/api/v1/problems/{number}/vote/withdraw");
    press(on, &uri, body, Some(&member.cookie)).await
}

/// The **Problem** numbered `number` as `cookie`'s browser reads it, a **Member's** or nobody's,
/// which finds it.
pub async fn found_problem(on: &impl OnTheSite, number: i64, cookie: Option<&str>) -> Value {
    let response = read(on, &format!("/api/v1/problems/{number}"), cookie).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body
}
