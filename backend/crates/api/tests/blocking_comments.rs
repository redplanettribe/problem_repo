//! What a block does to **Comments** (ADR 0020; spec #480, "Commands"; story 39), on a freshly
//! migrated Postgres per test: what `backend member block`, called as the `backend` binary calls
//! it, hides with `--hide-posts` and leaves without it, and what each reader then sees.
//!
//! The block itself, and what it does to **Problems**, is in `blocking.rs`, to **Solutions** in
//! `blocking_solutions.rs`; what the command logs is in `blocking_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{CommentToHide, MemberCommandError, hide_comment_by_number, unblock_by_username};
use axum::http::StatusCode;
use domain::comments::application::SentTo;
use domain::members::application::HiddenWithBlock;
use domain::problems::{PostKind, PostNumber};
use serde_json::Value;
use sqlx::PgPool;

use common::{
    LoggedIn, NewProblem, PROBLEM, SOLUTION, ana_and_two_posts, block, block_hiding_posts,
    comment_hides, hide_problem, hides, lock_comment, lock_post, logged_in_member, read_as,
    refuse_comment_hides, remove_comment_by_command, thread_uri, unhide_comment_by_command,
    unhide_comment_with_replies_by_command, until_a_statement_waits, until_statements_wait,
    votes_on_comments, with_comment, with_problem, with_reply, with_votes_on_comments,
    write_comment_as,
};

/// What the block answers when it hid `comments` **Comments** and no **Post**.
const fn only_comments(comments: u64) -> Result<Option<HiddenWithBlock>, MemberCommandError> {
    Ok(Some(HiddenWithBlock {
        problems: 0,
        solutions: 0,
        comments,
    }))
}

/// The numbers of the **Hidden** ones.
async fn hidden(pool: &PgPool) -> Vec<i64> {
    let rows = comment_hides(pool).await.into_iter();
    rows.filter(|row| row.hidden_at.is_some())
        .map(|row| row.number)
        .collect()
}

/// The places of the thread of `post` as `reader` sees them, nobody when `None`.
async fn thread(pool: &PgPool, post: PostNumber, reader: Option<&LoggedIn>) -> Value {
    let response = read_as(pool, &thread_uri(post), reader).await;
    assert_eq!(response.status, StatusCode::OK);
    response.body["comments"].clone()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_the_posts_hides_every_comment_and_reply_of_the_member_and_nobody_elses(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let mut theirs = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &jose, post, "Compren aquí").await;
        with_reply(&pool, &ana, comment, "No es el lugar").await;
        let under_their_own = with_reply(&pool, &jose, comment, "Sí lo es").await;
        let by_ana = with_comment(&pool, &ana, post, "Sigue igual").await;
        let under_anas = with_reply(&pool, &jose, by_ana, "Compren").await;
        theirs.extend([comment, under_their_own, under_anas]);
    }

    let blocked = block_hiding_posts(&pool, "jose", "spam", None).await;

    assert_eq!(blocked, only_comments(6));
    assert_eq!(hidden(&pool).await, theirs);
    let hides = comment_hides(&pool).await;
    let hides: Vec<_> = hides
        .iter()
        .filter(|row| theirs.contains(&row.number))
        .collect();
    for hide in &hides {
        assert_eq!(hide.hidden_at, hides[0].hidden_at);
        assert_eq!(hide.hidden_reason.as_deref(), Some("spam"));
        assert_eq!(hide.hidden_note, None);
        // Each for the block, a Reply under their own Comment too.
        assert!(!hide.hidden_with_comment);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_by_another_stays_in_view_and_the_blocked_member_sees_theirs_marked(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &jose, post, "Compren aquí").await;
        with_reply(&pool, &ana, comment, "No es el lugar").await;
        with_reply(&pool, &jose, comment, "Sí lo es").await;
    }

    block_hiding_posts(&pool, "jose", "spam", None)
        .await
        .unwrap();

    for post in [PROBLEM, SOLUTION] {
        for reader in [None, Some(&ana)] {
            let places = thread(&pool, post, reader).await;
            assert_eq!(places.as_array().unwrap().len(), 1);
            assert_eq!(places[0]["kind"], "unavailable");
            let replies = places[0]["replies"].as_array().unwrap();
            assert_eq!(replies.len(), 1);
            assert_eq!(replies[0]["text"][0]["text"], "No es el lugar");
            assert_eq!(replies[0]["hidden"], false);
        }
        let own = &thread(&pool, post, Some(&jose)).await[0];
        assert_eq!(own["kind"], "comment");
        assert_eq!(own["hidden"], true);
        assert_eq!(own["text"][0]["text"], "Compren aquí");
        assert_eq!(own["replies"][0]["hidden"], false);
        assert_eq!(own["replies"][1]["hidden"], true);
        assert_eq!(own["replies"][1]["text"][0]["text"], "Sí lo es");
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn without_hide_posts_no_comment_is_hidden(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let comment = with_comment(&pool, &jose, PROBLEM, "Uno").await;
    with_reply(&pool, &jose, comment, "Dos").await;

    block(&pool, &jose, "spam").await;

    assert_eq!(hidden(&pool).await, Vec::<i64>::new());
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_already_hidden_keeps_its_own_hide_and_a_placeholder_is_left(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let earlier = with_comment(&pool, &jose, PROBLEM, "Uno").await;
    let removed = with_comment(&pool, &jose, PROBLEM, "Dos").await;
    with_reply(&pool, &ana, removed, "Tres").await;
    let shown = with_comment(&pool, &jose, PROBLEM, "Cuatro").await;
    remove_comment_by_command(&pool, removed).await.unwrap();
    let note = Some("Names a neighbour");
    let to_hide = CommentToHide::read(&earlier.to_string(), "personal-data", note).unwrap();
    hide_comment_by_number(&pool, &to_hide).await.unwrap();
    let before = comment_hides(&pool).await;

    let blocked = block_hiding_posts(&pool, "jose", "spam", None).await;

    assert_eq!(blocked, only_comments(1));
    assert_eq!(hidden(&pool).await, [earlier, shown]);
    assert_eq!(comment_hides(&pool).await[..3], before[..3]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn those_under_a_hidden_post_and_under_their_own_post_are_hidden_too(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let own = with_problem(&pool, &jose, NewProblem::titled("Ofertas")).await;
    let under_own = with_comment(&pool, &jose, PostNumber::problem(own), "Uno").await;
    let under_hidden = with_comment(&pool, &jose, PROBLEM, "Dos").await;
    hide_problem(&pool, PROBLEM.number, "other", None).await;

    let blocked = block_hiding_posts(&pool, "jose", "spam", None).await;

    assert_eq!(
        blocked,
        Ok(Some(HiddenWithBlock {
            problems: 1,
            solutions: 0,
            comments: 2
        }))
    );
    assert_eq!(hidden(&pool).await, [under_own, under_hidden]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_failure_while_hiding_the_comments_hides_no_post_and_blocks_nobody(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    with_problem(&pool, &jose, NewProblem::titled("Ofertas")).await;
    with_comment(&pool, &jose, PROBLEM, "Uno").await;
    // The Comments are the last write of the transaction, so their failing proves that the block
    // and the hides of the Posts are rolled back with it.
    refuse_comment_hides(&pool).await;

    let blocked = block_hiding_posts(&pool, "jose", "spam", None).await;

    assert_eq!(blocked, Err(MemberCommandError::Failed));
    let problems = hides(&pool, PostKind::Problem).await;
    assert!(problems.iter().all(|hide| hide.1.is_none()));
    assert_eq!(hidden(&pool).await, Vec::<i64>::new());
    let unblocked = unblock_by_username(&pool, &common::block_list_key(), "jose").await;
    assert_eq!(unblocked, Err(MemberCommandError::NotBlocked));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn neither_unblocking_nor_showing_the_comment_above_shows_what_the_block_hid(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let comment = with_comment(&pool, &jose, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &jose, comment, "Dos").await;
    block_hiding_posts(&pool, "jose", "spam", None)
        .await
        .unwrap();

    unblock_by_username(&pool, &common::block_list_key(), "jose")
        .await
        .unwrap();
    assert_eq!(hidden(&pool).await, [comment, reply]);

    unhide_comment_with_replies_by_command(&pool, comment)
        .await
        .unwrap();
    assert_eq!(hidden(&pool).await, [reply]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn what_the_block_hides_keeps_its_votes_and_has_them_once_shown_again(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let comment = with_comment(&pool, &jose, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &jose, comment, "Dos").await;
    // Those the Blocked Member cast stay too.
    with_votes_on_comments(&pool, &[&ana, &jose], &[comment, reply]).await;
    let cast = votes_on_comments(&pool).await;

    block_hiding_posts(&pool, "jose", "spam", None)
        .await
        .unwrap();
    assert_eq!(hidden(&pool).await, [comment, reply]);
    assert_eq!(votes_on_comments(&pool).await, cast);

    for number in [comment, reply] {
        unhide_comment_by_command(&pool, number).await.unwrap();
    }
    assert_eq!(votes_on_comments(&pool).await, cast);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_the_member_was_already_writing_is_hidden_with_the_rest(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    // The write holds its Member and waits for the Comment, and the block waits for the write.
    let (written, blocked, ()) = tokio::join!(
        write_comment_as(&pool, &jose, SentTo::Comment(comment), "Dos"),
        async {
            until_a_statement_waits(&pool).await;
            block_hiding_posts(&pool, "jose", "spam", None).await
        },
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    assert_eq!(blocked, only_comments(1));
    assert_eq!(hidden(&pool).await, [written.unwrap().comment().number]);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_block_waits_for_the_post_before_it_holds_any_comment_under_it(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let jose = logged_in_member(&pool, "José").await;
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &jose, post, "Uno").await;
        let mut held = pool.begin().await.unwrap();
        lock_post(&mut held, post).await;

        // What removes a Post holds it and then takes its Comments, as is done here: were the
        // block holding one already, each would wait for the other.
        let (blocked, ()) = tokio::join!(block_hiding_posts(&pool, "jose", "spam", None), async {
            until_a_statement_waits(&pool).await;
            lock_comment(&mut held, comment).await;
            held.commit().await.unwrap();
        },);

        assert_eq!(blocked, only_comments(1));
    }
}
