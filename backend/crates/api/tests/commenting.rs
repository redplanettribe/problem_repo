//! Writing a **Comment** and a **Reply** (spec #480, "Writing"; stories 12, 13, 14 and 22), on a
//! freshly migrated Postgres per test: the use case over the adapters production uses, and the
//! rows it leaves. No route calls it yet, so nothing here goes through the router.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::CONSENT_VERSION;
use domain::comments::CommentTextError;
use domain::comments::application::{
    CommentWritten, EarlierComment, NotWritten, ReplyPlace, SentTo, WriteCommentError,
};
use domain::members::Member;
use domain::problems::PostNumber;
use sqlx::PgPool;
use time::Duration;

use common::{
    CommentRow, LoggedIn, NewProblem, PROBLEM, SOLUTION, ana_and_two_posts, block, count,
    hide_comment_by_command, hide_problem, hide_solution, leave_by_command, let_comments_age,
    logged_in_member, remove_comment_by_command, stored_comments, until_a_statement_waits,
    with_comment, with_problem, with_reply, write_comment_as, write_comment_hide, write_hide,
};

/// Stores `count` **Replies** by `poster` under the **Comment** numbered `comment`, and answers
/// their numbers.
async fn with_replies(pool: &PgPool, poster: &LoggedIn, comment: i64, count: usize) -> Vec<i64> {
    let mut numbers = Vec::with_capacity(count);
    for place in 1..=count {
        numbers.push(with_reply(pool, poster, comment, &format!("Respuesta {place}")).await);
    }
    numbers
}

/// A row by Beto, not a **Reply** unless `hangs_under` says so.
fn by_beto(number: i64, post: &str, hangs_under: Option<i64>, text: &str) -> CommentRow {
    CommentRow {
        number,
        post: post.to_owned(),
        hangs_under,
        text: Some(text.to_owned()),
        posted_by: Some("Beto".to_owned()),
    }
}

/// `member` as a request reads them when they consented to the **Privacy notice** before the one in
/// force.
fn on_an_older_notice(member: LoggedIn) -> LoggedIn {
    let read = &member.member;
    LoggedIn {
        member: Member::from_storage(
            read.id(),
            read.username().clone(),
            CONSENT_VERSION - 1,
            read.consented_at(),
        ),
        ..member
    }
}

const fn refused(refusal: NotWritten) -> Result<CommentWritten, WriteCommentError> {
    Err(WriteCommentError::NotWritten(refusal))
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_writes_a_comment_and_a_reply_under_a_post_of_each_kind(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;

    let mut numbers = Vec::new();
    for post in [PROBLEM, SOLUTION] {
        let comment = write_comment_as(&pool, &beto, SentTo::Post(post), " A mí también. ")
            .await
            .unwrap()
            .comment();
        assert_eq!((comment.post, comment.reply), (post, None));

        let sent_to = SentTo::Comment(comment.number);
        let reply = write_comment_as(&pool, &beto, sent_to, "Ya\r\n\r\n\r\nno.")
            .await
            .unwrap()
            .comment();
        let place = ReplyPlace {
            hangs_under: comment.number,
            sent_to: comment.number,
        };
        assert_eq!((reply.post, reply.reply), (post, Some(place)));
        assert!(reply.number > comment.number);
        numbers.extend([comment.number, reply.number]);
        // Two are as many as a minute takes.
        let_comments_age(&pool, Duration::minutes(1)).await;
    }

    assert_eq!(numbers, [1, 2, 3, 4]);
    assert_eq!(
        stored_comments(&pool).await,
        [
            by_beto(1, "problem 1", None, "A mí también."),
            by_beto(2, "problem 1", Some(1), "Ya\n\nno."),
            by_beto(3, "solution 1", None, "A mí también."),
            by_beto(4, "solution 1", Some(3), "Ya\n\nno."),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_to_a_reply_hangs_under_the_comment_and_says_which_it_was_sent_to(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    // The Solution's Comment is there too, so that a mix of the two Posts would show.
    let under_the_problem = with_comment(&pool, &ana, PROBLEM, "¿En qué cuadra?").await;
    let under_the_solution = with_comment(&pool, &ana, SOLUTION, "¿Tiene mapa?").await;

    for (post, comment) in [(PROBLEM, under_the_problem), (SOLUTION, under_the_solution)] {
        let first = with_reply(&pool, &ana, comment, "En la tercera.").await;

        let second = write_comment_as(&pool, &beto, SentTo::Comment(first), "Gracias.")
            .await
            .unwrap()
            .comment();

        assert_eq!(second.post, post);
        let place = ReplyPlace {
            hangs_under: comment,
            sent_to: first,
        };
        assert_eq!(second.reply, Some(place));
    }
    let hang: Vec<_> = stored_comments(&pool)
        .await
        .into_iter()
        .map(|row| (row.post, row.hangs_under))
        .collect();
    let [problem, solution] = ["problem 1", "solution 1"].map(str::to_owned);
    assert_eq!(
        hang,
        [
            (problem.clone(), None),
            (solution.clone(), None),
            (problem.clone(), Some(under_the_problem)),
            (problem, Some(under_the_problem)),
            (solution.clone(), Some(under_the_solution)),
            (solution, Some(under_the_solution)),
        ]
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_post_from_years_ago_still_takes_comments(pool: PgPool) {
    let ana = logged_in_member(&pool, "Ana").await;
    let old = NewProblem::titled("Baches en la avenida").posted_ago(Duration::days(3 * 365));
    let number = with_problem(&pool, &ana, old).await;

    let sent_to = SentTo::Post(PostNumber::problem(number));
    let written = write_comment_as(&pool, &ana, sent_to, "Ya hay una solución.").await;

    assert!(written.is_ok(), "{written:?}");
}

// The refusals, each before the ones after it.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn each_check_refuses_before_the_next_and_stores_nothing(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    block(&pool, &beto, "spam").await;
    let beto = on_an_older_notice(beto);
    let no_post = SentTo::Post(PostNumber::problem(99));

    let on_an_older_consent = write_comment_as(&pool, &beto, no_post, " ").await;
    let carla = logged_in_member(&pool, "Carla").await;
    block(&pool, &carla, "spam").await;
    let blocked = write_comment_as(&pool, &carla, no_post, " ").await;
    let diego = logged_in_member(&pool, "Diego").await;
    let blank = write_comment_as(&pool, &diego, no_post, " ").await;
    let under_no_post = write_comment_as(&pool, &diego, no_post, "Hola").await;
    let to_no_comment = write_comment_as(&pool, &diego, SentTo::Comment(99), "Hola").await;

    assert_eq!(
        on_an_older_consent,
        Err(WriteCommentError::ConsentNotCurrent)
    );
    assert_eq!(blocked, Err(WriteCommentError::Blocked));
    assert_eq!(blank, Err(WriteCommentError::Text(CommentTextError::Blank)));
    assert_eq!(under_no_post, refused(NotWritten::NoPost));
    assert_eq!(to_no_comment, refused(NotWritten::NoComment));
    assert_eq!(count(&pool, "comments").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_post_takes_no_comment_and_no_reply_not_even_from_its_poster(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let under_the_problem = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let under_the_solution = with_comment(&pool, &ana, SOLUTION, "Dos").await;
    hide_problem(&pool, PROBLEM.number, "spam", None).await;
    hide_solution(&pool, SOLUTION.number, "spam", None).await;

    for sent_to in [
        SentTo::Post(PROBLEM),
        SentTo::Post(SOLUTION),
        SentTo::Comment(under_the_problem),
        SentTo::Comment(under_the_solution),
    ] {
        let written = write_comment_as(&pool, &ana, sent_to, "Tres").await;
        assert_eq!(written, refused(NotWritten::HiddenPost), "{sent_to:?}");
    }
    assert_eq!(count(&pool, "comments").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_hidden_comment_takes_no_reply_not_even_through_one_in_view(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let hidden = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let in_view = with_reply(&pool, &ana, hidden, "Dos").await;
    hide_comment_by_command(&pool, hidden).await.unwrap();
    let comment = with_comment(&pool, &ana, PROBLEM, "Tres").await;
    let hidden_reply = with_reply(&pool, &ana, comment, "Cuatro").await;
    hide_comment_by_command(&pool, hidden_reply).await.unwrap();

    for answered in [hidden, in_view, hidden_reply] {
        let written = write_comment_as(&pool, &ana, SentTo::Comment(answered), "Cinco").await;
        assert_eq!(written, refused(NotWritten::HiddenComment), "{answered}");
    }
    assert_eq!(count(&pool, "comments").await, 4);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn under_a_placeholder_a_reply_that_remains_is_answered_and_the_placeholder_is_not(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let removed = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let remains = with_reply(&pool, &ana, removed, "Dos").await;
    remove_comment_by_command(&pool, removed).await.unwrap();
    // Two are as many as a minute takes, the removed one counted.
    let_comments_age(&pool, Duration::minutes(1)).await;

    let to_the_placeholder = write_comment_as(&pool, &ana, SentTo::Comment(removed), "Tres").await;
    let to_the_reply = write_comment_as(&pool, &ana, SentTo::Comment(remains), "Tres").await;

    assert_eq!(to_the_placeholder, refused(NotWritten::NoComment));
    let place = ReplyPlace {
        hangs_under: removed,
        sent_to: remains,
    };
    assert_eq!(to_the_reply.unwrap().comment().reply, Some(place));
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_member_who_left_the_site_writes_nothing(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    leave_by_command(&pool, &beto).await;

    let written = write_comment_as(&pool, &beto, SentTo::Post(PROBLEM), "Hola").await;

    assert_eq!(written, refused(NotWritten::NoMember));
    assert_eq!(count(&pool, "comments").await, 0);
}

// The cap on Replies.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_hundredth_reply_is_written_and_the_next_refused_with_hidden_ones_counted(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let replies = with_replies(&pool, &ana, comment, 99).await;
    hide_comment_by_command(&pool, replies[0]).await.unwrap();
    let reply_to = |answered, text| write_comment_as(&pool, &beto, SentTo::Comment(answered), text);

    let hundredth = reply_to(comment, "La última").await;
    let next = reply_to(comment, "Una más").await;
    let next_to_a_reply = reply_to(replies[1], "Una más").await;

    assert!(hundredth.is_ok(), "{hundredth:?}");
    assert_eq!(next, refused(NotWritten::Full));
    assert_eq!(next_to_a_reply, refused(NotWritten::Full));
    assert_eq!(count(&pool, "comments").await, 101);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn two_replies_at_once_to_a_comment_with_99_leave_100(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let replies = with_replies(&pool, &ana, comment, 99).await;

    // One to the Comment and one to a Reply under it, by two Members, so that only the lock on
    // the Comment above can hold them to the cap.
    let (first, second) = tokio::join!(
        write_comment_as(&pool, &carla, SentTo::Comment(comment), "Una más"),
        write_comment_as(&pool, &beto, SentTo::Comment(replies[0]), "Una más"),
    );

    let outcomes = [first, second];
    assert_eq!(
        outcomes.iter().filter(|written| written.is_ok()).count(),
        1,
        "{outcomes:?}"
    );
    assert!(
        outcomes.contains(&refused(NotWritten::Full)),
        "{outcomes:?}"
    );
    assert_eq!(count(&pool, "comments").await, 101);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_hundredth_reply_sent_again_leads_to_the_first_and_later_is_refused_naming_it(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    with_replies(&pool, &ana, comment, 99).await;
    let send = || write_comment_as(&pool, &beto, SentTo::Comment(comment), "Gracias.");
    let hundredth = send().await.unwrap().comment();

    let_comments_age(&pool, Duration::minutes(9)).await;
    let repeat = send().await;
    let_comments_age(&pool, Duration::minutes(1)).await;
    let duplicate = send().await;

    assert_eq!(repeat, Ok(CommentWritten::Repeat(hundredth)));
    let Err(WriteCommentError::NotWritten(NotWritten::AlreadyWritten(EarlierComment {
        comment: named,
        ..
    }))) = duplicate
    else {
        panic!("{duplicate:?} names no earlier Comment");
    };
    assert_eq!(named, hundredth);
    assert_eq!(count(&pool, "comments").await, 101);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_sent_again_once_the_comment_is_hidden_is_refused_as_hidden(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let send = || write_comment_as(&pool, &beto, SentTo::Comment(comment), "Gracias.");
    send().await.unwrap();
    hide_comment_by_command(&pool, comment).await.unwrap();

    let again = send().await;

    assert_eq!(again, refused(NotWritten::HiddenComment));
    assert_eq!(count(&pool, "comments").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_hundredth_reply_sent_twice_at_once_is_stored_once_and_the_other_is_a_repeat(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    with_replies(&pool, &ana, comment, 99).await;
    let send = || write_comment_as(&pool, &beto, SentTo::Comment(comment), "Gracias.");

    let (first, second) = tokio::join!(send(), send());

    let outcomes = [first.unwrap(), second.unwrap()];
    let stored = outcomes
        .iter()
        .filter(|written| matches!(written, CommentWritten::Stored(_)));
    assert_eq!(stored.count(), 1, "{outcomes:?}");
    assert_eq!(outcomes[0].comment(), outcomes[1].comment());
    assert_eq!(count(&pool, "comments").await, 101);
}

// What another write does at the same moment.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_comment_waits_for_a_hide_of_its_post_under_way_and_is_refused(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;

    for post in [PROBLEM, SOLUTION] {
        let mut hide = pool.begin().await.unwrap();
        write_hide(&mut *hide, post).await;
        let commit_once_the_comment_waits = async {
            until_a_statement_waits(&pool).await;
            hide.commit().await.unwrap();
        };
        let (written, ()) = tokio::join!(
            write_comment_as(&pool, &ana, SentTo::Post(post), "Hola"),
            commit_once_the_comment_waits,
        );

        assert_eq!(written, refused(NotWritten::HiddenPost), "{post:?}");
    }
    assert_eq!(count(&pool, "comments").await, 0);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_reply_waits_for_a_hide_of_the_comment_above_and_is_refused(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let reply = with_reply(&pool, &ana, comment, "Dos").await;
    let mut hide = pool.begin().await.unwrap();
    write_comment_hide(&mut *hide, comment).await;

    let commit_once_the_reply_waits = async {
        until_a_statement_waits(&pool).await;
        hide.commit().await.unwrap();
    };
    let (written, ()) = tokio::join!(
        write_comment_as(&pool, &ana, SentTo::Comment(reply), "Tres"),
        commit_once_the_reply_waits,
    );

    assert_eq!(written, refused(NotWritten::HiddenComment));
    assert_eq!(count(&pool, "comments").await, 2);
}
