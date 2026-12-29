//! What a **Report** about a **Comment** leaves in the logs, stored, repeated, refused, discarded
//! and failed, through the router and the same subscriber the `backend` binary installs, writing to
//! a buffer: never the text of either, a reply address nor a **Username**.
//!
//! A binary of its own with one test, for the reason `common/logging.rs` gives.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use axum::http::StatusCode;
use sqlx::PgPool;

use common::{
    PROBLEM, Site, ana_and_two_posts, capture_logs, hide_comment_by_command, logged_in_member,
    press, refuse_reports, with_comment,
};

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_report_about_a_comment_logs_its_number_and_never_a_text_or_a_name(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Bertoldo").await;
    let number = with_comment(&pool, &beto, PROBLEM, "Llamen al 0991234567").await;
    let hidden = with_comment(&pool, &beto, PROBLEM, "Llamen a Marco").await;
    let other = with_comment(&pool, &beto, PROBLEM, "Llamen a Rosa").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();
    let site = Site::new(&pool);
    let form = "reason=spam&text=Publicidad+de+Zutano&reply_address=mengano%40correo.com";
    // At `debug`, below production's `info`, so nothing logged at any level holds any of it.
    let (guard, buffer) = capture_logs("debug");

    // Stored, repeated, discarded, refused, and about one nobody may see.
    let honeypot = format!("{form}&website=x");
    let no_reason = form.replace("spam", "");
    for (number, body) in [
        (number, form),
        (number, form),
        (number, &honeypot),
        (number, &no_reason),
        (hidden, form),
    ] {
        let uri = format!("/api/v1/comments/{number}/reports");
        let response = press(&site, &uri, body, Some(&beto.cookie)).await;
        assert_eq!(response.status, StatusCode::SEE_OTHER);
    }
    // About another one, as one more about the first would be a repeat.
    refuse_reports(&pool).await;
    let uri = format!("/api/v1/comments/{other}/reports");
    let failed = press(&site, &uri, form, Some(&beto.cookie)).await;
    drop(guard);

    assert_eq!(failed.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(buffer.text().contains("cannot store the Report"));

    let logs = buffer.text();
    for kept_out in [
        "Llamen",
        "0991234567",
        "Marco",
        "Rosa",
        "Bertoldo",
        "bertoldo",
        "Zutano",
        "mengano",
    ] {
        assert!(!logs.contains(kept_out), "{kept_out:?} in {logs}");
    }
    for message in [
        "a Report was stored",
        "a Report that filled the honeypot was discarded",
    ] {
        let lines = buffer.lines_saying(message);
        assert_eq!(lines.len(), 1, "{message}: {logs}");
        assert_eq!(lines[0]["kind"], "comment");
        assert_eq!(lines[0]["number"], number);
    }
}
