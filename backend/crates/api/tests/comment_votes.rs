//! Casting and withdrawing a **Vote** on a **Comment** (spec #516, "The Vote" and "Locks"; stories
//! 2, 6 and 8), on a freshly migrated Postgres per test: the two use cases over the adapter
//! production uses, and the rows they leave. Where the two forms lead is in `voting_on_comments.rs`, and
//! what the use cases leave in the logs in `comment_vote_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use domain::problems::application::VoteError;
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{
    PROBLEM, SOLUTION, ana_and_two_posts, block, cast_vote_on_comment_as, count,
    hide_comment_by_command, hide_problem, hide_solution, leave_by_command, lock_comment,
    logged_in_member, remove_comment_as, unhide_comment_by_command, until_a_statement_waits,
    until_statements_wait, votes_on_comments, with_comment, with_reply,
    withdraw_vote_on_comment_as, write_comment_hide,
};

/// The **Votes** `held`, as [`votes_on_comments`] reads them.
fn votes(held: &[(i64, &str)]) -> Vec<(i64, String)> {
    held.iter()
        .map(|(number, username)| (*number, (*username).to_owned()))
        .collect()
}

async fn cast_at(pool: &PgPool) -> OffsetDateTime {
    sqlx::query_scalar("SELECT cast_at FROM comment_votes")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_and_a_reply_under_a_post_of_each_kind_take_one_from_their_own_member_too(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let mut held = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        let comment = with_comment(&pool, &ana, post, "Uno").await;
        let reply = with_reply(&pool, &beto, comment, "Dos").await;
        for number in [comment, reply] {
            for voter in [&ana, &beto] {
                assert_eq!(cast_vote_on_comment_as(&pool, voter, number).await, Ok(()));
            }
            held.extend([(number, "Ana"), (number, "Beto")]);
        }
    }

    assert_eq!(votes_on_comments(&pool).await, votes(&held));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn writing_a_comment_casts_nothing(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    with_reply(&pool, &ana, comment, "Dos").await;

    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn casting_again_keeps_the_vote_as_it_was_cast(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let before = OffsetDateTime::now_utc() - time::Duration::milliseconds(1);

    assert_eq!(cast_vote_on_comment_as(&pool, &ana, comment).await, Ok(()));
    let first = cast_at(&pool).await;
    assert_eq!(cast_vote_on_comment_as(&pool, &ana, comment).await, Ok(()));

    assert!(first >= before, "{first}");
    assert_eq!(cast_at(&pool).await, first);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_withdraws_their_own_vote_alone_and_again_with_nothing_to_withdraw(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let other = with_comment(&pool, &ana, SOLUTION, "Dos").await;
    for (voter, number) in [(&ana, comment), (&beto, comment), (&ana, other)] {
        cast_vote_on_comment_as(&pool, voter, number).await.unwrap();
    }

    for _ in 0..2 {
        let withdrawn = withdraw_vote_on_comment_as(&pool, &ana, comment).await;

        assert_eq!(withdrawn, Ok(()));
        assert_eq!(
            votes_on_comments(&pool).await,
            votes(&[(comment, "Beto"), (other, "Ana")])
        );
    }
    let under_the_solution = withdraw_vote_on_comment_as(&pool, &ana, other).await;
    assert_eq!(under_the_solution, Ok(()));
    assert_eq!(votes_on_comments(&pool).await, votes(&[(comment, "Beto")]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_is_none_even_to_its_member_and_keeps_its_votes(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    cast_vote_on_comment_as(&pool, &ana, comment).await.unwrap();
    hide_comment_by_command(&pool, comment).await.unwrap();

    for member in [&ana, &beto] {
        let cast = cast_vote_on_comment_as(&pool, member, comment).await;
        let withdrawn = withdraw_vote_on_comment_as(&pool, member, comment).await;

        assert_eq!(cast, Err(VoteError::NotFound));
        assert_eq!(withdrawn, Err(VoteError::NotFound));
    }
    assert_eq!(votes_on_comments(&pool).await, votes(&[(comment, "Ana")]));

    unhide_comment_by_command(&pool, comment).await.unwrap();
    let withdrawn = withdraw_vote_on_comment_as(&pool, &ana, comment).await;
    assert_eq!(withdrawn, Ok(()));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn one_under_a_hidden_post_of_either_kind_is_none_even_to_who_posted_both(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let under_the_problem = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let under_the_solution = with_comment(&pool, &ana, SOLUTION, "Dos").await;
    let comments = [under_the_problem, under_the_solution];
    for number in comments {
        cast_vote_on_comment_as(&pool, &ana, number).await.unwrap();
    }
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    for number in comments {
        let cast = cast_vote_on_comment_as(&pool, &ana, number).await;
        let withdrawn = withdraw_vote_on_comment_as(&pool, &ana, number).await;

        assert_eq!(cast, Err(VoteError::NotFound));
        assert_eq!(withdrawn, Err(VoteError::NotFound));
    }
    assert_eq!(count(&pool, "comment_votes").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_placeholder_is_none_and_neither_is_a_number_never_given(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &ana, comment, "Dos").await;
    remove_comment_as(&pool, &ana, comment).await.unwrap();

    for number in [comment, reply + 1] {
        let cast = cast_vote_on_comment_as(&pool, &ana, number).await;
        let withdrawn = withdraw_vote_on_comment_as(&pool, &ana, number).await;

        assert_eq!(cast, Err(VoteError::NotFound));
        assert_eq!(withdrawn, Err(VoteError::NotFound));
    }
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_in_view_under_a_hidden_comment_or_a_placeholder_takes_one(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let hidden = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let under_the_line = with_reply(&pool, &ana, hidden, "Dos").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();
    let removed = with_comment(&pool, &ana, SOLUTION, "Tres").await;
    let under_the_placeholder = with_reply(&pool, &ana, removed, "Cuatro").await;
    remove_comment_as(&pool, &ana, removed).await.unwrap();

    for reply in [under_the_line, under_the_placeholder] {
        assert_eq!(cast_vote_on_comment_as(&pool, &ana, reply).await, Ok(()));
        assert_eq!(votes_on_comments(&pool).await, votes(&[(reply, "Ana")]));
        let withdrawn = withdraw_vote_on_comment_as(&pool, &ana, reply).await;
        assert_eq!(withdrawn, Ok(()));
        assert_eq!(count(&pool, "comment_votes").await, 0);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_changes_nothing_and_neither_does_one_who_left(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    let voted = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let other = with_comment(&pool, &ana, PROBLEM, "Dos").await;
    cast_vote_on_comment_as(&pool, &beto, voted).await.unwrap();
    block(&pool, &beto, "spam").await;
    leave_by_command(&pool, &carla).await;

    for (member, refused) in [(&beto, VoteError::Blocked), (&carla, VoteError::NoMember)] {
        let cast = cast_vote_on_comment_as(&pool, member, other).await;
        let withdrawn = withdraw_vote_on_comment_as(&pool, member, voted).await;

        assert_eq!((cast, withdrawn), (Err(refused), Err(refused)));
    }
    assert_eq!(votes_on_comments(&pool).await, votes(&[(voted, "Beto")]));
}

// At the same moment as another write.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_casts_at_once_store_one_vote(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    let (first, second, ()) = tokio::join!(
        cast_vote_on_comment_as(&pool, &ana, comment),
        cast_vote_on_comment_as(&pool, &ana, comment),
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    assert_eq!((first, second), (Ok(()), Ok(())));
    assert_eq!(votes_on_comments(&pool).await, votes(&[(comment, "Ana")]));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_cast_while_its_comment_becomes_a_placeholder_is_refused_and_leaves_none(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    with_reply(&pool, &ana, comment, "Dos").await;
    // Holds the Comment until the removal and then the cast wait for it, in that order.
    let mut held = pool.begin().await.unwrap();
    lock_comment(&mut held, comment).await;

    let (removal, cast, ()) = tokio::join!(
        remove_comment_as(&pool, &ana, comment),
        async {
            until_a_statement_waits(&pool).await;
            cast_vote_on_comment_as(&pool, &beto, comment).await
        },
        async {
            until_statements_wait(&pool, 2).await;
            held.commit().await.unwrap();
        },
    );

    removal.unwrap();
    assert_eq!(cast, Err(VoteError::NotFound));
    assert_eq!(count(&pool, "comments").await, 2, "the placeholder stays");
    assert_eq!(count(&pool, "comment_votes").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_vote_waits_for_a_hide_of_its_comment_under_way_and_is_refused(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let mut hide = pool.begin().await.unwrap();
    write_comment_hide(&mut *hide, comment).await;

    let (cast, ()) = tokio::join!(cast_vote_on_comment_as(&pool, &ana, comment), async {
        until_a_statement_waits(&pool).await;
        hide.commit().await.unwrap();
    });

    assert_eq!(cast, Err(VoteError::NotFound));
    assert_eq!(count(&pool, "comment_votes").await, 0);
}
