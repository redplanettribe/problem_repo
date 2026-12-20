//! **Problems**: posting and editing one as a **Member**, and hiding one as a maintainer.

use api::{ProblemToHide, hide_problem_by_number};
use axum::body::Body;
use axum::http::{Method, header};
use sqlx::PgPool;

use super::{LoggedIn, NODE_PEER, Site, TestResponse, from_the_site};

/// What `backend problem hide --number 1 --reason personal-data` runs.
pub async fn hide_the_first(pool: &PgPool) {
    let problem = ProblemToHide::read("1", "personal-data", None).unwrap();
    hide_problem_by_number(pool, &problem).await.unwrap();
}

/// `member`'s browser on the site posting the form at `/publicar` with `body`, as the browser
/// writes it.
pub async fn post_problem_as(pool: &PgPool, member: &LoggedIn, body: &str) -> TestResponse {
    let request = from_the_site(Method::POST, "/api/v1/problems")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body.to_owned()))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

/// `member`'s browser on the site saving the edit form of the **Problem** numbered `number`
/// with `body`, as the browser writes it.
pub async fn edit_problem_as(
    pool: &PgPool,
    member: &LoggedIn,
    number: i64,
    body: &str,
) -> TestResponse {
    let request = from_the_site(Method::POST, &format!("/api/v1/problems/{number}/edit"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, &member.cookie)
        .body(Body::from(body.to_owned()))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}
