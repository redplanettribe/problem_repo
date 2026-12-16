//! Blocking a **Member** and lifting the block (ADR 0020), on a freshly migrated Postgres per
//! test: the maintainer's commands, called as the `backend` binary calls them, what a
//! **Blocked** Member can still do through the router, how the cleanup lifts a lapsed block,
//! and what the schema holds of one. What a block does to **Solutions** is in
//! `blocking_solutions.rs`, and what the command logs in `blocking_logging.rs`.
//!
//! The block sits on the **Login** row, so these tests read `logins` directly. Time moves by
//! rewriting `blocked_until`; nothing sleeps.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    MemberCommandError, MemberToBlock, UnreadableMemberCommand, block_by_username,
    unblock_by_username,
};
use axum::body::Body;
use axum::http::{Method, StatusCode, header};
use domain::members::application::PostsHidden;
use domain::members::{Block, MemberId};
use sqlx::PgPool;
use sqlx::postgres::PgQueryResult;
use time::{Date, Month, OffsetDateTime};

use common::{LoggedIn, NODE_PEER, Site, TestResponse, from_the_site, logged_in_member, send};

const FORM: &str = "application/x-www-form-urlencoded";

/// What `backend member block --username <username> --reason <reason> [--until <until>]`
/// runs.
async fn block(
    pool: &PgPool,
    username: &str,
    reason: &str,
    until: Option<&str>,
) -> Result<(), MemberCommandError> {
    let member = MemberToBlock::read(username, reason, until).unwrap();
    block_by_username(pool, &common::block_list_key(), &member)
        .await
        .map(|_| ())
}

/// What `backend member block --username <username> --reason <reason> --hide-posts` runs;
/// answers how many **Problems** it hid, and how many **Solutions**.
async fn block_hiding_posts(
    pool: &PgPool,
    username: &str,
    reason: &str,
    until: Option<&str>,
) -> Result<Option<PostsHidden>, MemberCommandError> {
    let member = MemberToBlock::read(username, reason, until)
        .unwrap()
        .hiding_posts();
    block_by_username(pool, &common::block_list_key(), &member).await
}

/// What `backend member unblock --username <username>` runs.
async fn unblock(pool: &PgPool, username: &str) -> Result<MemberId, MemberCommandError> {
    unblock_by_username(pool, &common::block_list_key(), username).await
}

/// Gives the **Member** one more email **Login**, `address`, which v1 never does but the
/// schema allows (ADR 0012).
async fn add_login(pool: &PgPool, member: &LoggedIn, address: &str) {
    sqlx::query("INSERT INTO logins (issuer, subject, member_id) VALUES ('email', $1, $2)")
        .bind(address)
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// What each **Login** records of a block, by its address: until when, and why.
async fn blocks(pool: &PgPool) -> Vec<(String, Option<OffsetDateTime>, Option<String>)> {
    sqlx::query_as("SELECT subject, blocked_until, blocked_reason FROM logins ORDER BY subject")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// The start of `day`, in UTC, when a block given that date lapses.
fn start_of(year: i32, month: Month, day: u8) -> OffsetDateTime {
    Date::from_calendar_date(year, month, day)
        .unwrap()
        .midnight()
        .assume_utc()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn blocking_records_the_reason_and_a_year_on_every_login_of_that_member_alone(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    add_login(&pool, &jose, "jose.otra@example.test").await;
    logged_in_member(&pool, "Ana").await;
    let before = OffsetDateTime::now_utc();

    block(&pool, "José", "spam", None).await.unwrap();

    let after = OffsetDateTime::now_utc();
    let blocks = blocks(&pool).await;
    assert_eq!(blocks[0], ("ana@example.test".to_owned(), None, None));
    for (address, until, reason) in &blocks[1..] {
        let until = until.unwrap();
        assert!(
            until >= Block::a_year_after(before) && until <= Block::a_year_after(after),
            "{address}: {until}"
        );
        assert_eq!(reason.as_deref(), Some("spam"), "{address}");
    }
    assert_eq!(blocks.len(), 3);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_username_is_matched_in_any_capitals_or_accents(pool: PgPool) {
    logged_in_member(&pool, "José").await;

    block(&pool, "JOSE", "other", None).await.unwrap();
    assert_eq!(blocks(&pool).await[0].2.as_deref(), Some("other"));

    unblock(&pool, "jOsÉ").await.unwrap();
    assert_eq!(blocks(&pool).await[0].2, None);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_block_lasts_until_the_start_of_the_day_given_in_utc(pool: PgPool) {
    logged_in_member(&pool, "José").await;

    block(&pool, "jose", "personal-data", Some("2030-03-01"))
        .await
        .unwrap();

    let blocks = blocks(&pool).await;
    assert_eq!(blocks[0].1, Some(start_of(2030, Month::March, 1)));
    assert_eq!(blocks[0].2.as_deref(), Some("personal-data"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn blocking_a_blocked_member_again_renews_the_block(pool: PgPool) {
    logged_in_member(&pool, "José").await;
    block(&pool, "jose", "spam", Some("2030-03-01"))
        .await
        .unwrap();

    block(&pool, "jose", "offensive-or-illegal", Some("2031-06-15"))
        .await
        .unwrap();

    let blocks = blocks(&pool).await;
    assert_eq!(blocks[0].1, Some(start_of(2031, Month::June, 15)));
    assert_eq!(blocks[0].2.as_deref(), Some("offensive-or-illegal"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn blocking_with_the_reason_each_of_the_four_names_records_it(pool: PgPool) {
    for (username, reason) in [
        ("ana", "personal-data"),
        ("beto", "spam"),
        ("carla", "offensive-or-illegal"),
        ("dario", "other"),
    ] {
        logged_in_member(&pool, username).await;

        block(&pool, username, reason, None).await.unwrap();
    }

    let reasons: Vec<Option<String>> = blocks(&pool).await.into_iter().map(|row| row.2).collect();
    let reasons: Vec<_> = reasons.iter().map(|reason| reason.as_deref()).collect();
    assert_eq!(
        reasons,
        [
            Some("personal-data"),
            Some("spam"),
            Some("offensive-or-illegal"),
            Some("other")
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_block_until_a_day_that_has_begun_says_so_and_changes_nothing(pool: PgPool) {
    logged_in_member(&pool, "José").await;
    let today = OffsetDateTime::now_utc().date();

    for day in [today.to_string(), "2020-01-01".to_owned()] {
        let blocked = block(&pool, "jose", "spam", Some(&day)).await;

        let error = blocked.unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("{day} has already begun in UTC; give a later date; nothing changed")
        );
    }
    assert_eq!(blocks(&pool).await[0].1, None);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_command_says_so_when_no_member_has_the_username(pool: PgPool) {
    logged_in_member(&pool, "José").await;

    let blocked = block(&pool, "nadie", "spam", None).await;
    let unblocked = unblock(&pool, "nadie").await;

    assert_eq!(blocked, Err(MemberCommandError::NoMember));
    assert_eq!(unblocked, Err(MemberCommandError::NoMember));
    assert_eq!(
        MemberCommandError::NoMember.to_string(),
        "no Member has that Username; nothing changed"
    );
    assert_eq!(blocks(&pool).await[0].1, None);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unblocking_clears_every_login_of_that_member_alone(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    add_login(&pool, &jose, "jose.otra@example.test").await;
    logged_in_member(&pool, "Ana").await;
    block(&pool, "jose", "spam", None).await.unwrap();
    block(&pool, "ana", "other", None).await.unwrap();

    let unblocked = unblock(&pool, "José").await;

    assert_eq!(unblocked, Ok(jose.member.id()));
    let blocks = blocks(&pool).await;
    assert_eq!(blocks[0].2.as_deref(), Some("other"));
    assert_eq!(
        blocks[1..],
        [
            ("jose.otra@example.test".to_owned(), None, None),
            ("jose@example.test".to_owned(), None, None)
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unblocking_a_member_who_is_not_blocked_says_so(pool: PgPool) {
    logged_in_member(&pool, "José").await;

    let unblocked = unblock(&pool, "jose").await;

    assert_eq!(unblocked, Err(MemberCommandError::NotBlocked));
    assert_eq!(
        unblocked.unwrap_err().to_string(),
        "that Member is not Blocked; nothing changed"
    );
}

#[test]
fn blocking_for_a_reason_that_is_not_one_of_the_four_is_refused() {
    for reason in ["", "abuse", "Spam", "personal_data", " spam"] {
        let read = MemberToBlock::read("ana", reason, None);

        assert_eq!(
            read,
            Err(UnreadableMemberCommand::UnknownReason(reason.to_owned())),
            "{reason:?}"
        );
    }
    assert_eq!(
        UnreadableMemberCommand::UnknownReason("abuse".to_owned()).to_string(),
        "`abuse` is not a reason to block a Member; give one of personal-data, spam, \
         offensive-or-illegal or other"
    );
}

#[test]
fn blocking_until_what_is_not_a_date_is_refused() {
    for until in [
        "",
        "01/03/2027",
        "2027-3-1",
        "2027-02-30",
        "2027-03-01T00:00",
    ] {
        let read = MemberToBlock::read("ana", "spam", Some(until));

        let error = read.unwrap_err();
        assert!(
            matches!(error, UnreadableMemberCommand::NotADate(_)),
            "{until:?}"
        );
        assert_eq!(
            error.to_string(),
            format!("`{until}` is not a date; write it as YYYY-MM-DD, such as 2026-12-01")
        );
    }
}

/// A browser with no cookies asks for a **Login code** for `email` and types the code it was
/// sent; answers what typing it was answered.
async fn log_in_with_a_code(site: &Site, email: &str) -> TestResponse {
    let request = from_the_site(Method::POST, "/api/v1/login/codes")
        .header(header::CONTENT_TYPE, FORM)
        .body(Body::from(format!("email={}", email.replace('@', "%40"))))
        .unwrap();
    let asked = site.send_from(NODE_PEER, request).await;
    assert_eq!(asked.header(header::LOCATION), "/entrar/codigo");
    let cookie = asked.header(header::SET_COOKIE).split(';').next().unwrap();
    let code = site.emails.last_code_sent_to(email).unwrap();
    let request = from_the_site(Method::POST, "/api/v1/login/attempt/code")
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, cookie)
        .body(Body::from(format!("code={code}")))
        .unwrap();
    site.send_from(NODE_PEER, request).await
}

/// A browser on the site posts a form with `body` to `uri`, with `cookie` as its cookies.
async fn post_form(pool: &PgPool, uri: &str, cookie: &str, body: &'static str) -> TestResponse {
    let request = from_the_site(Method::POST, uri)
        .header(header::CONTENT_TYPE, FORM)
        .header(header::COOKIE, cookie)
        .header("cf-connecting-ip", "203.0.113.7")
        .body(Body::from(body))
        .unwrap();
    Site::new(pool).send_from(NODE_PEER, request).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_is_sent_login_codes_and_logs_in(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    block(&pool, "jose", "spam", None).await.unwrap();
    let site = Site::new(&pool);

    let typed = log_in_with_a_code(&site, &jose.email).await;

    assert_eq!(typed.status, StatusCode::SEE_OTHER);
    assert_eq!(typed.header(header::LOCATION), "/");
    let cookies = typed.headers.get_all(header::SET_COOKIE);
    let mut cookies = cookies.iter().map(|cookie| cookie.to_str().unwrap());
    assert!(
        cookies.any(|cookie| cookie.starts_with("__Host-session=")),
        "no session cookie"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn blocking_ends_no_session_and_the_member_reads_as_before(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Falta alumbrado', '')")
        .execute(&pool)
        .await
        .unwrap();
    let me_before = send(&pool, Method::GET, "/api/v1/me", Some(&jose.cookie)).await;

    block(&pool, "jose", "spam", None).await.unwrap();

    let me = send(&pool, Method::GET, "/api/v1/me", Some(&jose.cookie)).await;
    assert_eq!(me.status, StatusCode::OK);
    // Only what `/perfil` needs to hide the Avatar's file control changes (spec #281).
    let mut me_body = me.body.clone();
    let mut before = me_before.body.clone();
    assert_eq!(
        me_body["avatarSetting"].take(),
        serde_json::json!({ "refusal": "blocked", "wait": null })
    );
    before["avatarSetting"].take();
    assert_eq!(me_body, before);
    for read in ["/api/v1/problems", "/api/v1/problems/1"] {
        let response = send(&pool, Method::GET, read, Some(&jose.cookie)).await;
        assert_eq!(response.status, StatusCode::OK, "{read}");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_accepts_a_changed_privacy_notice(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    sqlx::query("UPDATE members SET consent_version = $1")
        .bind(i64::from(api::CONSENT_VERSION) - 1)
        .execute(&pool)
        .await
        .unwrap();
    block(&pool, "jose", "spam", None).await.unwrap();

    let accepted = post_form(
        &pool,
        "/api/v1/me/consent",
        &jose.cookie,
        "accepts_privacy_notice=on",
    )
    .await;

    assert_eq!(accepted.status, StatusCode::SEE_OTHER);
    assert_eq!(accepted.header(header::LOCATION), "/");
    let me = send(&pool, Method::GET, "/api/v1/me", Some(&jose.cookie)).await;
    assert_eq!(me.body["consentIsCurrent"], true);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_sends_a_report(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    sqlx::query("INSERT INTO problems (title, description) VALUES ('Falta alumbrado', '')")
        .execute(&pool)
        .await
        .unwrap();
    block(&pool, "jose", "spam", None).await.unwrap();

    let reported = post_form(
        &pool,
        "/api/v1/problems/1/reports",
        &jose.cookie,
        "reason=spam&text=Es+publicidad.&reply_address=",
    )
    .await;

    assert_eq!(reported.status, StatusCode::SEE_OTHER);
    assert_eq!(
        reported.header(header::LOCATION),
        "/problemas/1-falta-alumbrado?aviso=reporte"
    );
    let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM reports")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_leaves_the_site(pool: PgPool) {
    let jose = logged_in_member(&pool, "José").await;
    block(&pool, "jose", "spam", None).await.unwrap();

    let left = send(&pool, Method::POST, "/api/v1/me/leave", Some(&jose.cookie)).await;

    assert_eq!(left.status, StatusCode::SEE_OTHER);
    let counts: (i64, i64) =
        sqlx::query_as("SELECT (SELECT count(*) FROM members), (SELECT count(*) FROM logins)")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(counts, (0, 0));
}

/// Moves the block of every **Login** of the **Member** `username` so it lapses `interval`
/// (Postgres syntax, such as `-1 minute`) from now.
async fn let_block_lapse_in(pool: &PgPool, username: &str, interval: &str) {
    sqlx::query(
        "UPDATE logins SET blocked_until = now() + $2::interval
         WHERE member_id = (SELECT id FROM members WHERE username = $1)",
    )
    .bind(username)
    .bind(interval)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_cleanup_lifts_a_block_once_its_date_has_passed_and_not_before(pool: PgPool) {
    for username in ["Ana", "Beto"] {
        logged_in_member(&pool, username).await;
        block(&pool, username, "spam", None).await.unwrap();
    }
    let_block_lapse_in(&pool, "Ana", "-1 minute").await;
    let_block_lapse_in(&pool, "Beto", "1 minute").await;

    api::clean_up(&pool, &common::empty_store(), &common::block_list_key())
        .await
        .unwrap();

    let blocks = blocks(&pool).await;
    assert_eq!(blocks[0], ("ana@example.test".to_owned(), None, None));
    assert_eq!(blocks[1].2.as_deref(), Some("spam"));
    assert!(blocks[1].1.is_some());
}

/// The constraint the database named when it refused `result`'s statement.
fn constraint_broken(result: Result<PgQueryResult, sqlx::Error>) -> Option<String> {
    let error = result.unwrap_err();
    error
        .as_database_error()
        .and_then(|error| error.constraint())
        .map(str::to_owned)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocks_reason_cannot_take_another_value(pool: PgPool) {
    logged_in_member(&pool, "José").await;

    for reason in ["abuse", "Spam", ""] {
        let updated = sqlx::query(
            "UPDATE logins SET blocked_until = now() + interval '1 day', blocked_reason = $1",
        )
        .bind(reason)
        .execute(&pool)
        .await;

        assert_eq!(
            constraint_broken(updated).as_deref(),
            Some("logins_blocked_reason_is_known"),
            "{reason:?}"
        );
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_login_is_blocked_until_a_date_exactly_when_it_is_blocked_for_a_reason(pool: PgPool) {
    logged_in_member(&pool, "José").await;

    for statement in [
        "UPDATE logins SET blocked_until = now()",
        "UPDATE logins SET blocked_reason = 'spam'",
    ] {
        let updated = sqlx::query(statement).execute(&pool).await;

        assert_eq!(
            constraint_broken(updated).as_deref(),
            Some("logins_blocked_with_a_reason"),
            "{statement}"
        );
    }
}

/// Stores a **Problem** titled `title`, **posted by** `poster`, and answers its number.
async fn posted_by(pool: &PgPool, poster: &LoggedIn, title: &str) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO problems (title, description, posted_by) VALUES ($1, '', $2)
         RETURNING number",
    )
    .bind(title)
    .bind(poster.member.id().as_uuid())
    .fetch_one(pool)
    .await
    .unwrap()
}

/// What each **Problem** records of a hide, by its number: when, why and the note.
async fn hides(
    pool: &PgPool,
) -> Vec<(i64, Option<OffsetDateTime>, Option<String>, Option<String>)> {
    sqlx::query_as(
        "SELECT number, hidden_at, hidden_reason, hidden_note FROM problems ORDER BY number",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

/// José posted Problems 1 and 3, and Ana Problem 2.
async fn jose_and_ana_posted(pool: &PgPool) {
    let jose = logged_in_member(pool, "José").await;
    let ana = logged_in_member(pool, "Ana").await;
    posted_by(pool, &jose, "Falta alumbrado").await;
    posted_by(pool, &ana, "Sin agua").await;
    posted_by(pool, &jose, "Calle rota").await;
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_the_posts_hides_every_problem_the_member_posted_for_the_blocks_reason(
    pool: PgPool,
) {
    jose_and_ana_posted(&pool).await;
    let before = OffsetDateTime::now_utc();

    let hidden = block_hiding_posts(&pool, "jose", "spam", Some("2030-03-01")).await;

    let after = OffsetDateTime::now_utc();
    assert_eq!(
        hidden,
        Ok(Some(PostsHidden {
            problems: 2,
            solutions: 0
        }))
    );
    let blocks = blocks(&pool).await;
    assert_eq!(blocks[0], ("ana@example.test".to_owned(), None, None));
    assert_eq!(
        blocks[1],
        (
            "jose@example.test".to_owned(),
            Some(start_of(2030, Month::March, 1)),
            Some("spam".to_owned())
        )
    );
    let hides = hides(&pool).await;
    for (number, hidden_at, reason, note) in [&hides[0], &hides[2]] {
        let hidden_at = hidden_at.unwrap();
        assert!(
            hidden_at >= before && hidden_at <= after,
            "{number}: {hidden_at}"
        );
        assert_eq!(reason.as_deref(), Some("spam"), "{number}");
        assert_eq!(*note, None, "{number}");
    }
    assert_eq!(hides[1], (2, None, None, None));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_problem_already_hidden_keeps_its_own_reason_note_and_time(pool: PgPool) {
    jose_and_ana_posted(&pool).await;
    sqlx::query(
        "UPDATE problems SET hidden_at = '2026-01-05T10:00:00Z',
         hidden_reason = 'personal-data', hidden_note = 'Names a neighbour' WHERE number = 1",
    )
    .execute(&pool)
    .await
    .unwrap();
    let earlier = hides(&pool).await[0].clone();

    let hidden = block_hiding_posts(&pool, "jose", "spam", None).await;

    assert_eq!(
        hidden,
        Ok(Some(PostsHidden {
            problems: 1,
            solutions: 0
        }))
    );
    let hides = hides(&pool).await;
    assert_eq!(hides[0], earlier);
    assert_eq!(hides[2].2.as_deref(), Some("spam"));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_posted_nothing_is_blocked_and_no_problem_is_hidden(pool: PgPool) {
    jose_and_ana_posted(&pool).await;
    logged_in_member(&pool, "Carla").await;

    let hidden = block_hiding_posts(&pool, "carla", "other", None).await;

    assert_eq!(
        hidden,
        Ok(Some(PostsHidden {
            problems: 0,
            solutions: 0
        }))
    );
    assert_eq!(blocks(&pool).await[1].2.as_deref(), Some("other"));
    assert!(hides(&pool).await.iter().all(|hide| hide.1.is_none()));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn without_hide_posts_the_member_is_blocked_and_no_problem_is_hidden(pool: PgPool) {
    jose_and_ana_posted(&pool).await;

    let member = MemberToBlock::read("jose", "spam", None).unwrap();
    let blocked = block_by_username(&pool, &common::block_list_key(), &member)
        .await
        .unwrap();

    assert_eq!(blocked, None);
    assert_eq!(blocks(&pool).await[1].2.as_deref(), Some("spam"));
    assert!(hides(&pool).await.iter().all(|hide| hide.1.is_none()));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_failure_while_hiding_the_posts_hides_nothing_and_blocks_nobody(pool: PgPool) {
    jose_and_ana_posted(&pool).await;
    // The hide is the second write of the transaction, so its failing proves the block, the
    // first, is rolled back with it.
    sqlx::query(
        "CREATE FUNCTION refuse_a_hide() RETURNS trigger LANGUAGE plpgsql AS
         $$ BEGIN RAISE EXCEPTION 'refused'; END $$",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TRIGGER refuse_a_hide BEFORE UPDATE OF hidden_at ON problems
         FOR EACH ROW EXECUTE FUNCTION refuse_a_hide()",
    )
    .execute(&pool)
    .await
    .unwrap();

    let hidden = block_hiding_posts(&pool, "jose", "spam", None).await;

    assert_eq!(hidden, Err(MemberCommandError::Failed));
    assert!(blocks(&pool).await.iter().all(|block| block.1.is_none()));
    assert!(hides(&pool).await.iter().all(|hide| hide.1.is_none()));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_block_refused_hides_nothing(pool: PgPool) {
    jose_and_ana_posted(&pool).await;

    let passed = block_hiding_posts(&pool, "jose", "spam", Some("2020-01-01")).await;
    let nobody = block_hiding_posts(&pool, "carla", "spam", None).await;

    assert_eq!(
        passed,
        Err(MemberCommandError::UntilHasPassed(
            Date::from_calendar_date(2020, Month::January, 1).unwrap()
        ))
    );
    assert_eq!(nobody, Err(MemberCommandError::NoMember));
    assert!(blocks(&pool).await.iter().all(|block| block.1.is_none()));
    assert!(hides(&pool).await.iter().all(|hide| hide.1.is_none()));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unblocking_shows_no_problem_the_block_hid(pool: PgPool) {
    jose_and_ana_posted(&pool).await;
    block_hiding_posts(&pool, "jose", "spam", None)
        .await
        .unwrap();
    let hidden = hides(&pool).await;

    unblock(&pool, "jose").await.unwrap();

    assert!(blocks(&pool).await.iter().all(|block| block.1.is_none()));
    assert_eq!(hides(&pool).await, hidden);
}
