//! **Removing** a **Comment** (spec #480, "Removing" and "Commands"; ADR 0022; stories 10, 25 and
//! 38), on a freshly migrated Postgres per test: the use case and the function the `backend` binary
//! calls, over the adapter production uses, and the rows they leave. The route a **Member** presses is
//! in `removing_comments_from_the_thread.rs`, what the thread then shows in `thread.rs`, and that the
//! caps go on counting a removed one in `commenting_limits.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::CommentCommandError;
use domain::comments::application::{
    CommentRemoved, NotWritten, RemoveCommentError, RemovedComment, SentTo, WriteCommentError,
};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

use common::{
    CommentRow, PROBLEM, SOLUTION, ana_and_two_posts, block, comment_records,
    consent_to_the_older_notice, count, hide_comment_by_command, hide_problem, hide_solution,
    leave_by_command, let_comments_age, lock_comment, logged_in_member, remove_comment_as,
    remove_comment_by_command, remove_comment_with_replies_by_command, stored_comments,
    until_a_statement_waits, until_statements_wait, voted_comments, with_comment,
    with_comment_edited_at, with_comment_report, with_reply, with_votes_on_comments,
    write_comment_as,
};

/// What a removal answers when it took `reports` **Reports** and no **Reply** with it.
const fn removed(reports: u64, leaves_placeholder: bool) -> CommentRemoved {
    CommentRemoved::Removed(RemovedComment {
        replies: 0,
        reports,
        leaves_placeholder,
    })
}

/// The number of every row and whether it holds a text, which a placeholder does not.
async fn rows(pool: &PgPool) -> Vec<(i64, bool)> {
    let rows = stored_comments(pool).await.into_iter();
    rows.map(|row| (row.number, row.text.is_some())).collect()
}

/// The numbers the records hold.
async fn recorded(pool: &PgPool) -> Vec<i64> {
    let records = comment_records(pool).await.into_iter();
    records.map(|record| record.number).collect()
}

// By its Member.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_with_no_replies_leaves_a_record_and_no_row(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for (post, named) in [(PROBLEM, "problem 1"), (SOLUTION, "solution 1")] {
        let before = OffsetDateTime::now_utc() - Duration::SECOND;
        let number = with_comment(&pool, &beto, post, "A mí también.").await;

        let removal = remove_comment_as(&pool, &beto, number).await;

        assert_eq!(removal, Ok(removed(0, false)));
        assert_eq!(rows(&pool).await, []);
        let record = comment_records(&pool).await.pop().unwrap();
        assert_eq!((record.number, record.post.as_str()), (number, named));
        assert!(record.written_at > before);
        assert_eq!(record.posted_by.as_deref(), Some("Beto"));
        assert_eq!((record.removed_reason, record.hidden_reason), (None, None));
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_with_replies_leaves_a_placeholder_that_goes_with_the_last_one(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    with_comment_edited_at(
        &pool,
        &beto,
        comment,
        "Uno y medio",
        OffsetDateTime::now_utc(),
    )
    .await;
    let first = with_reply(&pool, &ana, comment, "Dos").await;
    let last = with_reply(&pool, &beto, comment, "Tres").await;
    hide_comment_by_command(&pool, comment).await.unwrap();

    let removal = remove_comment_as(&pool, &beto, comment).await;

    // That it holds no date and no hide either is the table's check, which this row passed.
    assert_eq!(removal, Ok(removed(0, true)));
    assert_eq!(
        stored_comments(&pool).await[0],
        CommentRow {
            number: comment,
            post: "problem 1".to_owned(),
            hangs_under: None,
            text: None,
            posted_by: None,
        }
    );
    // The hide is kept in the record, by its reason.
    let record = comment_records(&pool).await.pop().unwrap();
    assert_eq!(record.hidden_reason.as_deref(), Some("spam"));

    remove_comment_as(&pool, &ana, first).await.unwrap();
    assert_eq!(rows(&pool).await, [(comment, false), (last, true)]);
    remove_comment_as(&pool, &beto, last).await.unwrap();
    assert_eq!(rows(&pool).await, []);
    assert_eq!(recorded(&pool).await, [comment, first, last]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_removes_theirs_blocked_on_an_older_consent_hidden_and_under_a_hidden_post(
    pool: PgPool,
) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let hidden = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let under_the_problem = with_comment(&pool, &beto, PROBLEM, "Dos").await;
    let under_the_solution = with_comment(&pool, &beto, SOLUTION, "Tres").await;
    let reply = with_reply(&pool, &beto, under_the_solution, "Cuatro").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;
    block(&pool, &beto, "spam").await;
    consent_to_the_older_notice(&pool, &beto).await;

    for number in [hidden, under_the_problem, reply, under_the_solution] {
        let removal = remove_comment_as(&pool, &beto, number).await;
        assert_eq!(removal, Ok(removed(0, false)), "{number}");
    }

    assert_eq!(rows(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn another_member_is_refused_whoever_posted_the_post_included(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &ana, comment, "Dos").await;

    // The Problem is Ana's, the Comment above Ana's Reply is Beto's, and the last is no number.
    for (member, number) in [(&ana, comment), (&beto, reply), (&ana, reply + 1)] {
        let removal = remove_comment_as(&pool, member, number).await;
        assert_eq!(removal, Err(RemoveCommentError::NoComment), "{number}");
    }

    assert_eq!(rows(&pool).await, [(comment, true), (reply, true)]);
    assert_eq!(count(&pool, "removed_comments").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_removal_sent_twice_at_once_is_one_and_the_other_says_it_was_done(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    with_reply(&pool, &ana, comment, "Dos").await;

    let (one, other) = tokio::join!(
        remove_comment_as(&pool, &ana, comment),
        remove_comment_as(&pool, &ana, comment),
    );

    let outcomes = [one.unwrap(), other.unwrap()];
    assert!(outcomes.contains(&removed(0, true)), "{outcomes:?}");
    assert!(
        outcomes.contains(&CommentRemoved::AlreadyRemoved),
        "{outcomes:?}"
    );
    assert_eq!(recorded(&pool).await, [comment]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_left_the_site_removes_nothing(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &beto, PROBLEM, "Uno").await;
    leave_by_command(&pool, &beto).await;

    let removal = remove_comment_as(&pool, &beto, comment).await;

    assert_eq!(removal, Err(RemoveCommentError::NoMember));
    assert_eq!(rows(&pool).await, [(comment, true)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_reports_go_with_it_and_those_of_others_stay(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &ana, comment, "Dos").await;
    for number in [comment, comment, reply] {
        with_comment_report(&pool, number).await;
    }

    // Its row stays as a placeholder, and its Reports go all the same.
    let removal = remove_comment_as(&pool, &ana, comment).await;

    assert_eq!(removal, Ok(removed(2, true)));
    assert_eq!(count(&pool, "reports").await, 1);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn its_votes_go_with_it_under_a_placeholder_too_and_those_on_others_stay(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let first = with_reply(&pool, &beto, comment, "Dos").await;
        let last = with_reply(&pool, &ana, comment, "Tres").await;
        let other = with_comment(&pool, &beto, post, "Cuatro").await;
        let all = [comment, first, last, other];
        with_votes_on_comments(&pool, &[&ana, &beto], &all).await;

        // Its row stays as a placeholder, which holds none.
        remove_comment_as(&pool, &ana, comment).await.unwrap();
        assert_eq!(voted_comments(&pool).await, [first, last, other]);
        remove_comment_as(&pool, &beto, first).await.unwrap();
        assert_eq!(voted_comments(&pool).await, [last, other]);
        remove_comment_as(&pool, &ana, last).await.unwrap();
        assert_eq!(voted_comments(&pool).await, [other]);
        remove_comment_as(&pool, &beto, other).await.unwrap();
        assert_eq!(count(&pool, "comment_votes").await, 0);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_record_tells_when_it_was_written_hidden_and_removed(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let_comments_age(&pool, Duration::hours(3)).await;
    let before_the_hide = OffsetDateTime::now_utc();
    hide_comment_by_command(&pool, comment).await.unwrap();
    let before_the_removal = OffsetDateTime::now_utc();

    remove_comment_as(&pool, &ana, comment).await.unwrap();

    let record = comment_records(&pool).await.pop().unwrap();
    assert!(record.written_at < before_the_hide - Duration::hours(2));
    let hidden_at = record.hidden_at.unwrap();
    assert!(hidden_at > before_the_hide && hidden_at < before_the_removal);
    assert!(record.removed_at >= before_the_removal);
}

// By a maintainer.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_command_removes_any_comment_with_its_reason_and_leaves_the_replies(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let by_nobody = with_comment(&pool, &beto, SOLUTION, "Uno").await;
    leave_by_command(&pool, &beto).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Dos").await;
    let reply = with_reply(&pool, &ana, comment, "Tres").await;

    for number in [by_nobody, comment] {
        assert_eq!(remove_comment_by_command(&pool, number).await, Ok(()));
    }

    assert_eq!(rows(&pool).await, [(comment, false), (reply, true)]);
    let records: Vec<_> = comment_records(&pool)
        .await
        .into_iter()
        .map(|record| (record.number, record.posted_by, record.removed_reason))
        .collect();
    let spam = || Some("spam".to_owned());
    assert_eq!(
        records,
        [
            (by_nobody, None, spam()),
            (comment, Some("Ana".to_owned()), spam()),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_command_with_replies_removes_them_all_and_leaves_no_placeholder(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let first = with_reply(&pool, &beto, comment, "Dos").await;
    let hidden = with_reply(&pool, &ana, comment, "Tres").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();
    let other = with_comment(&pool, &ana, PROBLEM, "Cuatro").await;
    let under_the_other = with_reply(&pool, &ana, other, "Cinco").await;

    let removal = remove_comment_with_replies_by_command(&pool, comment).await;

    assert_eq!(removal, Ok(()));
    assert_eq!(rows(&pool).await, [(other, true), (under_the_other, true)]);
    let records = comment_records(&pool).await;
    assert_eq!(recorded(&pool).await, [comment, first, hidden]);
    assert!(
        records
            .iter()
            .all(|record| record.removed_reason.as_deref() == Some("spam")),
        "{records:?}"
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_command_takes_the_votes_on_what_it_removes_and_no_others(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let alone = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let stays = with_reply(&pool, &beto, alone, "Dos").await;
    let with_replies = with_comment(&pool, &ana, SOLUTION, "Tres").await;
    let hidden = with_reply(&pool, &beto, with_replies, "Cuatro").await;
    let other = with_comment(&pool, &ana, SOLUTION, "Cinco").await;
    let all = [alone, stays, with_replies, hidden, other];
    with_votes_on_comments(&pool, &[&ana, &beto], &all).await;
    // A Hidden one keeps its Votes until it is Removed.
    hide_comment_by_command(&pool, hidden).await.unwrap();

    remove_comment_by_command(&pool, alone).await.unwrap();
    assert_eq!(
        voted_comments(&pool).await,
        [stays, with_replies, hidden, other]
    );
    remove_comment_with_replies_by_command(&pool, with_replies)
        .await
        .unwrap();
    assert_eq!(voted_comments(&pool).await, [stays, other]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_command_refuses_a_number_never_given_and_one_already_removed(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let gone = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let placeholder = with_comment(&pool, &ana, PROBLEM, "Dos").await;
    let reply = with_reply(&pool, &ana, placeholder, "Tres").await;
    for number in [gone, placeholder] {
        remove_comment_as(&pool, &ana, number).await.unwrap();
    }

    for number in [gone, placeholder] {
        let refused = Err(CommentCommandError::AlreadyRemoved(number));
        assert_eq!(remove_comment_by_command(&pool, number).await, refused);
        // Nor does it reach the Replies under a placeholder.
        let with_replies = remove_comment_with_replies_by_command(&pool, number).await;
        assert_eq!(with_replies, refused);
    }
    let never_given = remove_comment_by_command(&pool, reply + 1).await;
    assert_eq!(never_given, Err(CommentCommandError::NoComment(reply + 1)));

    assert_eq!(rows(&pool).await, [(placeholder, false), (reply, true)]);
    // The records are the ones Ana's own removals left.
    let records = comment_records(&pool).await;
    assert!(records.iter().all(|record| record.removed_reason.is_none()));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_older_than_a_day_is_recorded_with_nobody(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let_comments_age(&pool, Duration::hours(25)).await;

    remove_comment_as(&pool, &ana, comment).await.unwrap();

    assert_eq!(comment_records(&pool).await[0].posted_by, None);
}

// With a Reply written at the same moment. Each test holds the Comment above until both wait for
// it, so the one that came first goes first.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_written_just_before_the_last_one_goes_keeps_the_placeholder(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let last = with_reply(&pool, &ana, comment, "Dos").await;
    remove_comment_as(&pool, &ana, comment).await.unwrap();
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    let (written, removal, ()) = tokio::join!(
        write_comment_as(&pool, &beto, SentTo::Comment(last), "Tres"),
        async {
            until_a_statement_waits(&pool).await;
            remove_comment_as(&pool, &ana, last).await
        },
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    assert_eq!(removal, Ok(removed(0, false)));
    let written = written.unwrap().comment().number;
    assert_eq!(rows(&pool).await, [(comment, false), (written, true)]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_written_just_after_the_last_one_goes_is_refused(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let last = with_reply(&pool, &ana, comment, "Dos").await;
    remove_comment_as(&pool, &ana, comment).await.unwrap();
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    let (removal, written, ()) = tokio::join!(
        remove_comment_as(&pool, &ana, last),
        async {
            until_a_statement_waits(&pool).await;
            write_comment_as(&pool, &beto, SentTo::Comment(last), "Tres").await
        },
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    assert_eq!(removal, Ok(removed(0, false)));
    assert_eq!(
        written,
        Err(WriteCommentError::NotWritten(NotWritten::NoComment))
    );
    assert_eq!(rows(&pool).await, []);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_written_as_a_comment_with_none_goes_leaves_a_placeholder_above_it(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    let (written, removal, ()) = tokio::join!(
        write_comment_as(&pool, &beto, SentTo::Comment(comment), "Dos"),
        async {
            until_a_statement_waits(&pool).await;
            remove_comment_as(&pool, &ana, comment).await
        },
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    assert_eq!(removal, Ok(removed(0, true)));
    let written = written.unwrap().comment().number;
    assert_eq!(rows(&pool).await, [(comment, false), (written, true)]);
}
