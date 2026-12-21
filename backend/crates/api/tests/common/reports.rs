//! **Reports** on a **Post**, stored by the adapter that stores one a visitor sends.

use api::PgReportRepository;
use domain::problems::{PostId, PostKind, PostNumber};
use domain::reports::application::ReportRepository;
use domain::reports::{Report, TypedReport};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::Outcome;

/// A **Report** a test arranges: what a person filled in, the client it came from and when it was
/// received. With no text and no reply address, from a client no test names and received just now
/// unless the test says otherwise, so a test states only what differs.
#[derive(Debug, Clone)]
pub struct NewReport {
    reason: String,
    text: String,
    reply_address: String,
    client: String,
    received_at: OffsetDateTime,
}

impl NewReport {
    /// A **Report** given for `reason`, by the name the form posts.
    pub fn for_reason(reason: &str) -> Self {
        Self {
            reason: reason.to_owned(),
            text: String::new(),
            reply_address: String::new(),
            client: "192.0.2.254".to_owned(),
            received_at: OffsetDateTime::now_utc(),
        }
    }

    /// Explained as `text`.
    pub fn saying(mut self, text: &str) -> Self {
        text.clone_into(&mut self.text);
        self
    }

    /// To be replied to at `address`.
    pub fn reply_to(mut self, address: &str) -> Self {
        address.clone_into(&mut self.reply_address);
        self
    }

    /// Sent from `client`, as the API groups clients.
    pub fn sent_from(mut self, client: &str) -> Self {
        client.clone_into(&mut self.client);
        self
    }

    /// Received `ago` before now.
    pub fn received_ago(mut self, ago: Duration) -> Self {
        self.received_at = OffsetDateTime::now_utc() - ago;
        self
    }

    /// Received at the moment `at`.
    pub const fn received_at(mut self, at: OffsetDateTime) -> Self {
        self.received_at = at;
        self
    }
}

/// Stores `report` about `post`, through the adapter that stores a **Report** a visitor sends, and
/// emails nobody. No cap is asked, so a test fills one without meeting it.
pub async fn with_report(pool: &PgPool, post: PostNumber, report: NewReport) {
    let typed = TypedReport {
        reason: &report.reason,
        text: &report.text,
        reply_address: &report.reply_address,
    };
    let entity = Report::new(
        post_id(pool, post).await,
        typed,
        report.client,
        report.received_at,
    )
    .unwrap_or_else(|error| panic!("this is no Report: {error}"));
    PgReportRepository::new(pool).insert(&entity).await.unwrap();
}

/// Stores `count` copies of `report` about `post`, as [`with_report`] does. `{n}` in the client is
/// the copy's place in the count, from 1, so that each can come from a client of its own.
pub async fn with_reports(pool: &PgPool, post: PostNumber, count: usize, report: &NewReport) {
    for place in 1..=count {
        let client = report.client.replace("{n}", &place.to_string());
        with_report(pool, post, report.clone().sent_from(&client)).await;
    }
}

/// The id of `post`, which must be stored.
async fn post_id(pool: &PgPool, post: PostNumber) -> PostId {
    let sql = match post.kind {
        PostKind::Problem => "SELECT id FROM problems WHERE number = $1",
        PostKind::Solution => "SELECT id FROM solutions WHERE number = $1",
    };
    let id: Uuid = sqlx::query_scalar(sql)
        .bind(post.number)
        .fetch_one(pool)
        .await
        .unwrap();
    PostId {
        kind: post.kind,
        id,
    }
}

/// Inserts the row of a **Report** about every **Problem** given for `reason`, whether or not it
/// is one of the four, and answers what the database said: for the test of the schema's rule about
/// reasons, which the entity holds before the database does.
pub async fn insert_report_row(pool: &PgPool, reason: &str) -> Outcome {
    sqlx::query(
        "INSERT INTO reports (problem_id, reason, text, received_at)
         SELECT id, $1, '', now() FROM problems",
    )
    .bind(reason)
    .execute(pool)
    .await
}
