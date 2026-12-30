//! Hiding a **Comment** and showing it again, alone and with its **Replies** (spec #480,
//! "Commands"; ADR 0022; story 37), on a freshly migrated Postgres per test: the functions the
//! `backend` binary calls and what they leave stored. What each reader then sees is in `thread.rs`
//! and `one_comment.rs`, and that a **Hidden** one still counts in `commenting_limits.rs` and
//! `commenting.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{CommentCommandError, CommentToHide, hide_comment_by_number};
use domain::comments::application::{NotWritten, SentTo, WriteCommentError};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

use common::{
    PROBLEM, SOLUTION, ana_and_two_posts, comment_hides, hide_comment_by_command,
    hide_comment_with_replies_by_command, hide_problem, hide_solution, leave_by_command,
    lock_comment, logged_in_member, remove_comment_by_command, unhide_comment_by_command,
    unhide_comment_with_replies_by_command, unhide_problem, unhide_solution,
    until_a_statement_waits, until_statements_wait, votes_on_comments, with_comment, with_reply,
    with_votes_on_comments, write_comment_as,
};

/// The number of each **Hidden** row, its reason and whether it was **Hidden** with the **Comment**
/// above it.
async fn hidden(pool: &PgPool) -> Vec<(i64, String, bool)> {
    let rows = comment_hides(pool).await.into_iter();
    rows.filter_map(|row| Some((row.number, row.hidden_reason?, row.hidden_with_comment)))
        .collect()
}

fn row(number: i64, reason: &str, with_comment: bool) -> (i64, String, bool) {
    (number, reason.to_owned(), with_comment)
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hide_records_when_why_and_the_note_and_showing_it_again_clears_them(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &ana, comment, "Dos").await;
        let before = comment_hides(&pool).await;
        for number in [comment, reply] {
            let asked_at = OffsetDateTime::now_utc() - Duration::SECOND;
            let note = Some("  Names a neighbour ");
            let to_hide = CommentToHide::read(&number.to_string(), "personal-data", note).unwrap();

            hide_comment_by_number(&pool, &to_hide).await.unwrap();

            let hides = comment_hides(&pool).await;
            let hide = hides.iter().find(|row| row.number == number).unwrap();
            assert!(hide.hidden_at.unwrap() > asked_at);
            assert_eq!(hide.hidden_reason.as_deref(), Some("personal-data"));
            assert_eq!(hide.hidden_note.as_deref(), Some("Names a neighbour"));
            assert_eq!(hidden(&pool).await, [row(number, "personal-data", false)]);

            unhide_comment_by_command(&pool, number).await.unwrap();
            assert_eq!(comment_hides(&pool).await, before);
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn with_replies_one_hidden_before_keeps_its_reason_and_stays_hidden_after(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let own_reason = with_reply(&pool, &beto, comment, "Dos").await;
    let together = with_reply(&pool, &beto, comment, "Tres").await;
    let other = with_comment(&pool, &ana, PROBLEM, "Cuatro").await;
    with_reply(&pool, &ana, other, "Cinco").await;
    let personal_data = CommentToHide::read(&own_reason.to_string(), "personal-data", None);
    hide_comment_by_number(&pool, &personal_data.unwrap())
        .await
        .unwrap();

    hide_comment_with_replies_by_command(&pool, comment)
        .await
        .unwrap();

    let kept = row(own_reason, "personal-data", false);
    assert_eq!(
        hidden(&pool).await,
        [
            row(comment, "spam", false),
            kept.clone(),
            row(together, "spam", true)
        ]
    );

    unhide_comment_with_replies_by_command(&pool, comment)
        .await
        .unwrap();
    assert_eq!(hidden(&pool).await, [kept]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn without_replies_each_command_leaves_them_as_they_are(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &ana, comment, "Dos").await;

    hide_comment_by_command(&pool, comment).await.unwrap();
    assert_eq!(hidden(&pool).await, [row(comment, "spam", false)]);
    unhide_comment_by_command(&pool, comment).await.unwrap();

    hide_comment_with_replies_by_command(&pool, comment)
        .await
        .unwrap();
    unhide_comment_by_command(&pool, comment).await.unwrap();
    // Left so on purpose, it no longer comes back with a later hide of the Comment.
    let left_hidden = [row(reply, "spam", false)];
    assert_eq!(hidden(&pool).await, left_hidden);
    hide_comment_by_command(&pool, comment).await.unwrap();
    unhide_comment_with_replies_by_command(&pool, comment)
        .await
        .unwrap();
    assert_eq!(hidden(&pool).await, left_hidden);
    // It is shown by its own number, as any other.
    unhide_comment_by_command(&pool, reply).await.unwrap();
    assert_eq!(hidden(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_by_nobody_and_one_under_a_hidden_post_are_hidden_and_shown_too(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut comments = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        comments.push(with_comment(&pool, &beto, post, "Uno").await);
    }
    leave_by_command(&pool, &beto).await;
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    for number in comments {
        assert_eq!(hide_comment_by_command(&pool, number).await, Ok(()));
        assert_eq!(hidden(&pool).await, [row(number, "spam", false)]);
        assert_eq!(unhide_comment_by_command(&pool, number).await, Ok(()));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_command_refuses_what_it_cannot_change_and_changes_nothing(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let shown = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let hidden_one = with_comment(&pool, &ana, PROBLEM, "Dos").await;
    with_reply(&pool, &ana, hidden_one, "Tres").await;
    hide_comment_by_command(&pool, hidden_one).await.unwrap();
    let gone = with_comment(&pool, &ana, PROBLEM, "Cuatro").await;
    let placeholder = with_comment(&pool, &ana, PROBLEM, "Cinco").await;
    let last = with_reply(&pool, &ana, placeholder, "Seis").await;
    for number in [gone, placeholder] {
        remove_comment_by_command(&pool, number).await.unwrap();
    }
    let before = comment_hides(&pool).await;

    let already_hidden = Err(CommentCommandError::AlreadyHidden(hidden_one));
    let again = hide_comment_by_command(&pool, hidden_one).await;
    assert_eq!(again, already_hidden);
    // Nor does it reach the Replies of one hidden alone before.
    let with_replies = hide_comment_with_replies_by_command(&pool, hidden_one).await;
    assert_eq!(with_replies, already_hidden);
    let not_hidden = unhide_comment_by_command(&pool, shown).await;
    assert_eq!(not_hidden, Err(CommentCommandError::NotHidden(shown)));
    for (number, refusal) in [
        (gone, CommentCommandError::AlreadyRemoved(gone)),
        (
            placeholder,
            CommentCommandError::AlreadyRemoved(placeholder),
        ),
        (last + 1, CommentCommandError::NoComment(last + 1)),
    ] {
        let refused = Err(refusal);
        assert_eq!(hide_comment_by_command(&pool, number).await, refused);
        let with_replies = hide_comment_with_replies_by_command(&pool, number).await;
        assert_eq!(with_replies, refused);
        assert_eq!(unhide_comment_by_command(&pool, number).await, refused);
        let with_replies = unhide_comment_with_replies_by_command(&pool, number).await;
        assert_eq!(with_replies, refused);
    }

    assert_eq!(comment_hides(&pool).await, before);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_and_showing_a_comment_or_its_post_keeps_the_votes(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut comments = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &beto, comment, "Dos").await;
        with_votes_on_comments(&pool, &[&ana, &beto], &[comment, reply]).await;
        comments.push(comment);
    }
    let cast = votes_on_comments(&pool).await;
    assert_eq!(cast.len(), 8);

    for number in comments {
        hide_comment_by_command(&pool, number).await.unwrap();
        assert_eq!(votes_on_comments(&pool).await, cast);
        unhide_comment_by_command(&pool, number).await.unwrap();
        assert_eq!(votes_on_comments(&pool).await, cast);
        hide_comment_with_replies_by_command(&pool, number)
            .await
            .unwrap();
        assert_eq!(votes_on_comments(&pool).await, cast);
        unhide_comment_with_replies_by_command(&pool, number)
            .await
            .unwrap();
        assert_eq!(votes_on_comments(&pool).await, cast);
    }
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;
    assert_eq!(votes_on_comments(&pool).await, cast);
    unhide_problem(&pool, PROBLEM.number).await;
    unhide_solution(&pool, SOLUTION.number).await;
    assert_eq!(votes_on_comments(&pool).await, cast);
}

// With a Reply written at the same moment. Each test holds the Comment until both wait for it, so
// the one that came first goes first.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_written_just_before_a_hide_with_replies_is_hidden_with_them(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    let (written, hide, ()) = tokio::join!(
        write_comment_as(&pool, &ana, SentTo::Comment(comment), "Dos"),
        async {
            until_a_statement_waits(&pool).await;
            hide_comment_with_replies_by_command(&pool, comment).await
        },
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    assert_eq!(hide, Ok(()));
    let written = written.unwrap().comment().number;
    assert_eq!(
        hidden(&pool).await,
        [row(comment, "spam", false), row(written, "spam", true)]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_written_just_after_a_hide_is_refused(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    let (hide, written, ()) = tokio::join!(
        hide_comment_by_command(&pool, comment),
        async {
            until_a_statement_waits(&pool).await;
            write_comment_as(&pool, &ana, SentTo::Comment(comment), "Dos").await
        },
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    assert_eq!(hide, Ok(()));
    assert_eq!(
        written,
        Err(WriteCommentError::NotWritten(NotWritten::HiddenComment))
    );
}
