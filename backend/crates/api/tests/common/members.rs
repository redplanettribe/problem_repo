//! **Members**, their **Logins** and sessions, and the **Pending login** of a person who has yet
//! to become one.
//!
//! The Member, their Login, their session and the Pending login are stored by the same
//! functions the API uses, so each token is hashed in one place. SQL stores only what no adapter
//! does, and each helper that runs it says so.

use api::{
    CONSENT_VERSION, CommentsOnLeaving, LOGIN_COOKIE, LoginToken, MemberCommandError,
    MemberToBlock, PgLoginAttemptRepository, PgMemberRepository, PgSessionRepository,
    SESSION_COOKIE, SessionToken, block_by_username, insert_member, leave_by_username,
    login_cookie, session_cookie,
};
use axum::http::header;
use domain::members::application::{
    HiddenWithBlock, LoginAttemptRepository, MemberRepository, start_session,
};
use domain::members::{EmailAddress, LoginAttempt, LoginCode, Member, MemberId, Username};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::{
    OnTheSite, TestResponse, assert_sent_to, block_list_key, empty_store, press, read,
    set_login_destination,
};

/// A **Member** logged in on one device.
pub struct LoggedIn {
    pub member: Member,
    /// The address of the Member's email **Login**.
    pub email: String,
    /// The `Cookie` header the Member's browser sends.
    pub cookie: String,
}

/// Creates a **Member** called `username` who consented to the current **Privacy notice**
/// just now, with the email **Login** `<username>@example.test`, and logs them in.
pub async fn logged_in_member(pool: &PgPool, username: &str) -> LoggedIn {
    let member = Member::new(
        MemberId::new(Uuid::now_v7()),
        Username::new(username).unwrap(),
        CONSENT_VERSION,
        // Whole seconds, so the Member reads back from Postgres, which keeps microseconds,
        // exactly as it was stored.
        OffsetDateTime::now_utc().replace_nanosecond(0).unwrap(),
    );
    let email = format!("{}@example.test", member.username().folded());
    let mut transaction = pool.begin().await.unwrap();
    insert_member(&mut transaction, &member, &email)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    let cookie = log_in(pool, &member).await;
    LoggedIn {
        member,
        email,
        cookie,
    }
}

/// Logs `member` in on one more device and answers the `Cookie` header that browser sends.
pub async fn log_in(pool: &PgPool, member: &Member) -> String {
    let token = SessionToken::generate().unwrap();
    let sessions = PgSessionRepository::new(pool);
    start_session(
        &sessions,
        token.hash(),
        member.id(),
        OffsetDateTime::now_utc(),
    )
    .await
    .unwrap();
    cookie_header(&session_cookie(&token), SESSION_COOKIE)
}

/// The dev seed's `vecina` (backend/seeds/dev.sql), logged in on one device.
pub async fn seeded_vecina(pool: &PgPool) -> LoggedIn {
    seeded_member(pool, "vecina").await
}

/// The dev seed's `username`, logged in on one device. Only their id is read back; the seed
/// already stored them.
pub async fn seeded_member(pool: &PgPool, username: &str) -> LoggedIn {
    let id: Uuid = sqlx::query_scalar("SELECT id FROM members WHERE username = $1")
        .bind(username)
        .fetch_one(pool)
        .await
        .unwrap();
    let member = Member::new(
        MemberId::new(id),
        Username::new(username).unwrap(),
        CONSENT_VERSION,
        OffsetDateTime::now_utc(),
    );
    let cookie = log_in(pool, &member).await;
    LoggedIn {
        member,
        email: format!("{username}@example.test"),
        cookie,
    }
}

/// Gives `member` one more email **Login**, `address`, which v1 never does, so no adapter
/// stores it, but the schema allows (ADR 0012).
pub async fn with_login(pool: &PgPool, member: &LoggedIn, address: &str) {
    sqlx::query("INSERT INTO logins (issuer, subject, member_id) VALUES ('email', $1, $2)")
        .bind(address)
        .bind(member.member.id().as_uuid())
        .execute(pool)
        .await
        .unwrap();
}

/// Makes `member`'s consent stale: it is to the **Privacy notice** before the one in force,
/// given when they gave it. No adapter stores one, since the version only moves with a release.
pub async fn consent_to_the_older_notice(pool: &PgPool, member: &LoggedIn) {
    sqlx::query("UPDATE members SET consent_version = $2 WHERE id = $1")
        .bind(member.member.id().as_uuid())
        .bind(i64::from(CONSENT_VERSION) - 1)
        .execute(pool)
        .await
        .unwrap();
}

/// Undoes [`consent_to_the_older_notice`]: `member`'s consent is to the **Privacy notice** in
/// force again, through the adapter that records one, given at the moment `member` holds. So it
/// also undoes time passed for that consent, such as the end of their first day.
pub async fn consent_to_the_notice_in_force(pool: &PgPool, member: &LoggedIn) {
    let member = &member.member;
    PgMemberRepository::new(pool, &block_list_key())
        .record_consent(member.id(), CONSENT_VERSION, member.consented_at())
        .await
        .unwrap();
}

/// What `backend member block --username <the member's> --reason <reason>` runs, on every
/// **Login** of `member`, for a year.
pub async fn block(pool: &PgPool, member: &LoggedIn, reason: &str) {
    let username = member.member.username().as_typed();
    let block = MemberToBlock::read(username, reason, None).unwrap();
    block_by_username(pool, &block_list_key(), &block)
        .await
        .unwrap();
}

/// What `backend member block --username <username> --reason <reason> [--until <until>]
/// --hide-posts` runs;
/// answers how many of each it hid.
pub async fn block_hiding_posts(
    pool: &PgPool,
    username: &str,
    reason: &str,
    until: Option<&str>,
) -> Result<Option<HiddenWithBlock>, MemberCommandError> {
    let member = MemberToBlock::read(username, reason, until)
        .unwrap()
        .hiding_posts();
    block_by_username(pool, &block_list_key(), &member).await
}

/// `member` leaves the site by what `backend member leave --username <the member's>` runs, for a
/// test about what stays once they are gone.
pub async fn leave_by_command(pool: &PgPool, member: &LoggedIn) {
    run_leave(pool, member, CommentsOnLeaving::Stay).await;
}

/// The same with `--remove-comments`.
pub async fn leave_removing_comments_by_command(pool: &PgPool, member: &LoggedIn) {
    run_leave(pool, member, CommentsOnLeaving::Remove).await;
}

async fn run_leave(pool: &PgPool, member: &LoggedIn, comments: CommentsOnLeaving) {
    let username = member.member.username().as_typed();
    let left = leave_by_username(pool, &empty_store(), &block_list_key(), username, comments)
        .await
        .unwrap();
    assert!(left.is_some(), "{username} did not leave");
}

/// A **Member** called `username` who joined and left the site just now, as
/// [`leave_by_command`] has them leave.
pub async fn departed_member(pool: &PgPool, username: &str) {
    let member = logged_in_member(pool, username).await;
    leave_by_command(pool, &member).await;
}

/// Someone who proved just now that they control `email` picks the **Username** `username` and
/// consents, through the router, as anyone becoming a **Member** does. Answers the `Cookie`
/// header their browser sends from then on.
pub async fn come_back(pool: &PgPool, email: &str, username: &str) -> String {
    let pending = pending_login(pool, email).await;
    let form = format!("username={username}&is_15_or_older=on&accepts_privacy_notice=on");
    let back = press(pool, "/api/v1/members", form, Some(&pending)).await;
    assert_sent_to(&back, "/?aviso=bienvenida");
    session_cookie_from(&back)
}

/// Records that a **Member** left `ago` before now, and answers the id they had. Stored through
/// the adapter that applies a leave again, which records the departure of a Member the database
/// does not hold, so nobody else is touched and no **Username** is retired.
pub async fn with_departure(pool: &PgPool, ago: Duration) -> Uuid {
    let member_id = Uuid::now_v7();
    PgMemberRepository::new(pool, &block_list_key())
        .erase_again(
            MemberId::new(member_id),
            CommentsOnLeaving::Stay,
            OffsetDateTime::now_utc() - ago,
        )
        .await
        .unwrap();
    member_id
}

/// Erases `member` with the writes of a release that knew only the tables of **Members** and of
/// **Logins** (ADR 0007): what else names them is left to the schema's references.
pub async fn erase_as_the_first_release(pool: &PgPool, member: &LoggedIn) {
    erase_with(
        pool,
        member,
        &[
            "DELETE FROM sessions WHERE member_id = $1",
            "DELETE FROM logins WHERE member_id = $1",
            "DELETE FROM members WHERE id = $1",
        ],
    )
    .await;
}

/// [`erase_as_the_first_release`], by a release that also knew who posted a **Problem**, and so
/// left theirs posted by nobody itself.
pub async fn erase_as_a_release_with_posting(pool: &PgPool, member: &LoggedIn) {
    erase_with(
        pool,
        member,
        &[
            "DELETE FROM sessions WHERE member_id = $1",
            "DELETE FROM logins WHERE member_id = $1",
            "UPDATE problems SET posted_by = NULL WHERE posted_by = $1",
            "DELETE FROM members WHERE id = $1",
        ],
    )
    .await;
}

/// Runs `writes`, whose one parameter is the id of `member`, in one transaction.
async fn erase_with(pool: &PgPool, member: &LoggedIn, writes: &[&'static str]) {
    let mut transaction = pool.begin().await.unwrap();
    for write in writes {
        sqlx::query(*write)
            .bind(member.member.id().as_uuid())
            .execute(&mut *transaction)
            .await
            .unwrap();
    }
    transaction.commit().await.unwrap();
}

/// Puts `count` **Login codes** on record, as the caps on asking for one count them, the latest
/// sent a second before `latest_ago` ago and each one a second before the next, and no login
/// attempt: a log no adapter writes by itself. `{n}` in `address` and in `client` is the code's
/// number, so one call can record codes for as many addresses or clients.
pub async fn with_login_code_sends(
    pool: &PgPool,
    count: i32,
    address: &str,
    client: &str,
    latest_ago: Duration,
) {
    sqlx::query(
        "INSERT INTO sent_login_codes (address, client, sent_at)
         SELECT replace($1, '{n}', n::text), replace($2, '{n}', n::text),
                now() - $3 - n * interval '1 second'
         FROM generate_series(1, $4) AS n",
    )
    .bind(address)
    .bind(client)
    .bind(latest_ago)
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

/// Lets every login attempt lead to `destination`, which this version does not know, as a newer
/// one, rolled back from, may have left it.
pub async fn with_login_destination_of_a_newer_version(pool: &PgPool, destination: &str) {
    sqlx::query("ALTER TABLE login_attempts DROP CONSTRAINT login_attempts_destination_is_known")
        .execute(pool)
        .await
        .unwrap();
    set_login_destination(pool, destination).await.unwrap();
}

/// Stands up a **Pending login**: a browser proved just now that it controls `email`
/// (lowercase, as it is stored), which is no **Member**'s **Login**, and has yet to pick a
/// **Username**. Answers the `Cookie` header that browser sends.
pub async fn pending_login(pool: &PgPool, email: &str) -> String {
    let now = OffsetDateTime::now_utc();
    let token = start_login_attempt(pool, email, now).await;
    hold(pool, &token, now).await;
    cookie_header(&login_cookie(&token), LOGIN_COOKIE)
}

/// Stands up a login attempt whose **Login code** was sent to `email` just now and has not been
/// typed. The send is on record, as asking for one leaves it. Answers the `Cookie` header of the
/// browser that asked for it.
pub async fn unverified_login_attempt(pool: &PgPool, email: &str) -> String {
    let token = start_login_attempt(pool, email, OffsetDateTime::now_utc()).await;
    cookie_header(&login_cookie(&token), LOGIN_COOKIE)
}

/// Stores a login attempt for `email` whose code expires `code_expires_in` from now and, when
/// `hold_expires_in` is given, was verified so that its hold as a **Pending login** ends that
/// long from now; each is negative for the past. The send of its code is on record too, at the
/// moment the attempt started.
pub async fn with_login_attempt(
    pool: &PgPool,
    email: &str,
    code_expires_in: Duration,
    hold_expires_in: Option<Duration>,
) {
    let now = OffsetDateTime::now_utc();
    let started_at = now + code_expires_in - LoginAttempt::CODE_LIFETIME;
    let token = start_login_attempt(pool, email, started_at).await;
    if let Some(hold_expires_in) = hold_expires_in {
        hold(
            pool,
            &token,
            now + hold_expires_in - LoginAttempt::PENDING_LOGIN_LIFETIME,
        )
        .await;
    }
}

/// Starts a login attempt for `email` at `now`, through the adapter that stores it with the
/// record of its code's send.
async fn start_login_attempt(pool: &PgPool, email: &str, now: OffsetDateTime) -> LoginToken {
    let token = LoginToken::generate().unwrap();
    let code_hash = token.code_hash(LoginCode::new(123_456).unwrap());
    let address = EmailAddress::new(email).unwrap();
    let attempt = LoginAttempt::start(token.hash(), address, code_hash, now);
    PgLoginAttemptRepository::new(pool)
        .start(&attempt, "203.0.113.7", now)
        .await
        .unwrap();
    token
}

/// Holds the login attempt of `token` as a **Pending login** verified at `verified_at`.
async fn hold(pool: &PgPool, token: &LoginToken, verified_at: OffsetDateTime) {
    let held = PgLoginAttemptRepository::new(pool)
        .hold_as_pending_login(
            token.hash(),
            verified_at,
            LoginAttempt::hold_ends(verified_at),
        )
        .await
        .unwrap();
    assert!(held, "the attempt was not held as a Pending login");
}

/// The `Cookie` header of the session `response` started, as the browser sends it from then
/// on.
pub fn session_cookie_from(response: &TestResponse) -> String {
    let set_cookie = response
        .headers
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().unwrap())
        .find(|value| value.starts_with(&format!("{SESSION_COOKIE}=")))
        .expect("no session cookie");
    cookie_header(set_cookie, SESSION_COOKIE)
}

/// The `Cookie` header a browser sends after being answered `set_cookie`, which sets the
/// cookie called `name`: its name and value, without the attributes.
fn cookie_header(set_cookie: &str, name: &str) -> String {
    let pair = set_cookie.split(';').next().unwrap();
    assert!(pair.starts_with(name), "{set_cookie}");
    pair.to_owned()
}

/// `member` presses "Sí, dejar el sitio" with the box about their **Comments** unticked, for a test
/// that reads the answer.
pub async fn leave_the_site_as(on: &impl OnTheSite, member: &LoggedIn) -> TestResponse {
    press(on, "/api/v1/me/leave", "", Some(&member.cookie)).await
}

/// `member` leaves as [`leave_the_site_as`] has them, and lands on the farewell.
pub async fn leave_by_the_form(on: &impl OnTheSite, member: &LoggedIn) {
    let left = leave_the_site_as(on, member).await;
    assert_sent_to(&left, "/?aviso=despedida");
}

/// `member` ticks "Eliminar también mis comentarios", presses "Sí, dejar el sitio" and lands on the
/// farewell.
pub async fn leave_removing_comments(on: &impl OnTheSite, member: &LoggedIn) {
    let form = "remove_comments=on";
    let left = press(on, "/api/v1/me/leave", form, Some(&member.cookie)).await;
    assert_sent_to(&left, "/?aviso=despedida");
}

/// `reader`'s browser reading `uri`, or nobody's when there is no reader.
pub async fn read_as(on: &impl OnTheSite, uri: &str, reader: Option<&LoggedIn>) -> TestResponse {
    read(on, uri, reader.map(|reader| reader.cookie.as_str())).await
}
