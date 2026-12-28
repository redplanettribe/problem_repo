//! The limits on writing a **Comment** and the repeated one (spec #480, "The limits"; ADR 0019;
//! stories 18, 21 and 42), on a freshly migrated Postgres per test: the use cases over the adapters
//! production uses, since no route calls them yet.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{EmailToOperator, RecordingSender};
use axum::http::StatusCode;
use domain::comments::application::{
    CommentWritten, CommentingState, EarlierComment, NotWritten, SentTo, WriteCommentError,
};
use domain::members::Member;
use domain::problems::{CapReached, PostNumber, Wait};
use sqlx::PgPool;
use time::Duration;

use common::{
    LoggedIn, NewProblem, NewSolution, block, commenting_state_of, count, leave_a_placeholder,
    let_comments_age, logged_in_member, post_problem_as, remove_comment_leaving_its_record,
    with_comment, with_comments_ago, with_problem, with_reply, with_solution, write_comment_as,
    write_comment_hide, write_comment_telling,
};

const PROBLEM: PostNumber = PostNumber::problem(1);
const SOLUTION: PostNumber = PostNumber::solution(1);

/// Ana, who posted a **Problem** and a **Solution**, both numbered 1.
async fn ana_and_two_posts(pool: &PgPool) -> LoggedIn {
    let ana = logged_in_member(pool, "Ana").await;
    let problem = with_problem(pool, &ana, NewProblem::titled("Baches en la avenida")).await;
    let solution = with_solution(pool, &ana, NewSolution::named("Mapita"), problem).await;
    assert_eq!((problem, solution), (PROBLEM.number, SOLUTION.number));
    ana
}

/// `member` as a request reads them two days after they consented, past their first day.
fn past_their_first_day(member: LoggedIn) -> LoggedIn {
    let read = &member.member;
    LoggedIn {
        member: Member::from_storage(
            read.id(),
            read.username().clone(),
            read.consent_version(),
            read.consented_at() - Duration::days(2),
        ),
        ..member
    }
}

const fn over(reached: CapReached) -> Result<CommentWritten, WriteCommentError> {
    Err(WriteCommentError::NotWritten(NotWritten::CapReached(
        reached,
    )))
}

// The caps of a Member.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_third_in_a_minute_is_refused_and_the_form_never_says_so(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let first = write_comment_as(&pool, &beto, SentTo::Post(PROBLEM), "Uno")
        .await
        .unwrap()
        .comment();
    let reply = write_comment_as(&pool, &beto, SentTo::Comment(first.number), "Dos").await;
    assert!(reply.is_ok(), "{reply:?}");

    let third = write_comment_as(&pool, &beto, SentTo::Post(SOLUTION), "Tres").await;

    assert_eq!(third, over(CapReached::PerMinute(Wait::Minutes(1))));
    assert_eq!(count(&pool, "comments").await, 2);
    assert_eq!(
        commenting_state_of(&pool, &beto).await,
        CommentingState::Open
    );
    let_comments_age(&pool, Duration::minutes(1)).await;
    let a_minute_later = write_comment_as(&pool, &beto, SentTo::Post(SOLUTION), "Tres").await;
    assert!(a_minute_later.is_ok(), "{a_minute_later:?}");
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_eleventh_of_a_first_day_is_refused_with_every_kind_and_state_counted(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    // Nine of Beto's in every way one counts: under both Posts, a Reply, Hidden and Removed.
    let under_the_problem = with_comments_ago(&pool, &beto, PROBLEM, 5, Duration::hours(2)).await;
    with_comments_ago(&pool, &beto, SOLUTION, 3, Duration::hours(2)).await;
    with_reply(&pool, &beto, under_the_problem[0], "Respuesta").await;
    let_comments_age(&pool, Duration::hours(1)).await;
    write_comment_hide(&pool, under_the_problem[1]).await;
    remove_comment_leaving_its_record(&pool, under_the_problem[2]).await;
    // Somebody else's count for nothing here.
    with_comment(&pool, &ana, PROBLEM, "De Ana").await;
    assert_eq!(
        commenting_state_of(&pool, &beto).await,
        CommentingState::Open
    );

    let tenth = write_comment_as(&pool, &beto, SentTo::Post(SOLUTION), "Diez").await;
    let eleventh = write_comment_as(&pool, &beto, SentTo::Post(PROBLEM), "Once").await;

    assert!(tenth.is_ok(), "{tenth:?}");
    // The oldest were written 3 hours ago, so they leave the day in 21.
    let reached = CapReached::FirstDay(Wait::Hours(21));
    assert_eq!(eleventh, over(reached));
    assert_eq!(
        commenting_state_of(&pool, &beto).await,
        CommentingState::CapReached(reached)
    );
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_fifty_first_of_a_day_is_refused(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = past_their_first_day(logged_in_member(&pool, "Beto").await);
    with_comments_ago(&pool, &beto, PROBLEM, 49, Duration::hours(4)).await;
    assert_eq!(
        commenting_state_of(&pool, &beto).await,
        CommentingState::Open
    );

    let fiftieth = write_comment_as(&pool, &beto, SentTo::Post(SOLUTION), "Cincuenta").await;
    let next = write_comment_as(&pool, &beto, SentTo::Post(SOLUTION), "Una más").await;

    assert!(fiftieth.is_ok(), "{fiftieth:?}");
    let reached = CapReached::PerDay(Wait::Hours(20));
    assert_eq!(next, over(reached));
    assert_eq!(
        commenting_state_of(&pool, &beto).await,
        CommentingState::CapReached(reached)
    );
    assert_eq!(count(&pool, "comments").await, 50);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_blocked_member_reads_the_block_over_a_cap(pool: PgPool) {
    ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    with_comments_ago(&pool, &beto, PROBLEM, 10, Duration::hours(1)).await;
    block(&pool, &beto, "spam").await;

    assert_eq!(
        commenting_state_of(&pool, &beto).await,
        CommentingState::Blocked
    );
}

// The caps of the site.

/// The email that tells the **Operator** the **Comment** numbered `number` filled the site's cap,
/// said as `limit_and_window`.
fn cap_filled_by(number: i64, limit_and_window: &str) -> EmailToOperator {
    EmailToOperator {
        from: "avisos@login.example.test".to_owned(),
        to: "operador@example.test".to_owned(),
        subject: "El sitio llegó a su límite de comentarios".to_owned(),
        body: format!(
            "AVISO: con el comentario {number} el sitio llegó a su límite de {limit_and_window}, \
             contando las respuestas. Nadie puede escribir otro hasta que pase ese plazo; \
             publicar, leer y reportar siguen abiertos.\n\
             \n\
             Si es un abuso, puedes ocultar un comentario con `backend comment hide` y bloquear a \
             un Miembro con `backend member block`.\n"
        ),
        reply_to: None,
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn filling_a_cap_of_the_site_closes_commenting_alone_and_tells_the_operator_once(
    pool: PgPool,
) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    let removed = with_comments_ago(&pool, &ana, PROBLEM, 199, Duration::minutes(30)).await[0];
    // A Removed one keeps counting for the site too.
    remove_comment_leaving_its_record(&pool, removed).await;
    let emails = RecordingSender::default();
    let post = SentTo::Post(SOLUTION);

    let fills = write_comment_telling(&pool, &emails, &beto, post, "Doscientos").await;
    let next = write_comment_telling(&pool, &emails, &carla, post, "Uno más").await;

    let Ok(CommentWritten::StoredFillingSiteCap(comment, _)) = fills else {
        panic!("{fills:?} fills no cap");
    };
    // The others were written 30 minutes ago, so the hour lets one more in 30 minutes.
    let reached = CapReached::SiteWide(Wait::Minutes(30));
    assert_eq!(next, over(reached));
    assert_eq!(
        commenting_state_of(&pool, &carla).await,
        CommentingState::CapReached(reached)
    );
    assert_eq!(
        emails.sent_to_operator(),
        [cap_filled_by(comment.number, "200 comentarios en una hora")]
    );
    let problem = "title=Falta+alumbrado&description=Desde+marzo.&category=seguridad";
    let posted = post_problem_as(&pool, &carla, problem).await;
    assert_eq!(posted.status, StatusCode::SEE_OTHER);
    assert_eq!(count(&pool, "problems").await, 2);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_six_hundred_and_first_of_a_day_across_the_site_is_refused(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let beto = logged_in_member(&pool, "Beto").await;
    let carla = logged_in_member(&pool, "Carla").await;
    with_comments_ago(&pool, &ana, PROBLEM, 599, Duration::hours(3)).await;
    let emails = RecordingSender::default();
    let post = SentTo::Post(PROBLEM);

    let fills = write_comment_telling(&pool, &emails, &beto, post, "Seiscientos").await;
    let next = write_comment_telling(&pool, &emails, &carla, post, "Uno más").await;

    assert!(fills.is_ok(), "{fills:?}");
    let reached = CapReached::SiteWide(Wait::Hours(21));
    assert_eq!(next, over(reached));
    assert_eq!(
        commenting_state_of(&pool, &carla).await,
        CommentingState::CapReached(reached)
    );
    assert_eq!(
        emails.sent_to_operator(),
        [cap_filled_by(600, "600 comentarios en 24 horas")]
    );
}

// The same Comment again.

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_text_in_the_same_place_leads_to_the_first_and_later_is_refused(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let under_the_problem = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    for sent_to in [
        SentTo::Post(PROBLEM),
        SentTo::Post(SOLUTION),
        SentTo::Comment(under_the_problem),
    ] {
        let beto = logged_in_member(&pool, &format!("Beto{}", count(&pool, "members").await)).await;
        let first = write_comment_as(&pool, &beto, sent_to, "Gracias.")
            .await
            .unwrap()
            .comment();
        // A Hidden one still counts.
        write_comment_hide(&pool, first.number).await;
        let stored = count(&pool, "comments").await;

        let_comments_age(&pool, Duration::minutes(9)).await;
        let repeat = write_comment_as(&pool, &beto, sent_to, " Gracias. ").await;
        let_comments_age(&pool, Duration::minutes(1)).await;
        let duplicate = write_comment_as(&pool, &beto, sent_to, "Gracias.").await;

        assert_eq!(repeat, Ok(CommentWritten::Repeat(first)));
        let Err(WriteCommentError::NotWritten(NotWritten::AlreadyWritten(EarlierComment {
            comment,
            ..
        }))) = duplicate
        else {
            panic!("{duplicate:?} names no earlier Comment");
        };
        assert_eq!(comment, first);
        assert_eq!(count(&pool, "comments").await, stored);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_text_in_another_place_is_written(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let first = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let second = with_comment(&pool, &ana, PROBLEM, "¿Cuándo?").await;
    let beto = logged_in_member(&pool, "Beto").await;

    for sent_to in [
        SentTo::Post(PROBLEM),
        SentTo::Post(SOLUTION),
        SentTo::Comment(first),
        SentTo::Comment(second),
    ] {
        let written = write_comment_as(&pool, &beto, sent_to, "Gracias.").await;

        assert!(
            matches!(written, Ok(CommentWritten::Stored(_))),
            "{sent_to:?}: {written:?}"
        );
        let_comments_age(&pool, Duration::minutes(1)).await;
    }
    assert_eq!(count(&pool, "comments").await, 6);
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_text_of_a_removed_comment_may_be_written_again(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let removed = with_comment(&pool, &ana, PROBLEM, "Uno").await;
    let with_a_reply = with_comment(&pool, &ana, SOLUTION, "Uno").await;
    with_reply(&pool, &ana, with_a_reply, "Dos").await;
    remove_comment_leaving_its_record(&pool, removed).await;
    leave_a_placeholder(&pool, with_a_reply).await;
    let_comments_age(&pool, Duration::minutes(1)).await;
    let ana = past_their_first_day(ana);

    for post in [PROBLEM, SOLUTION] {
        let written = write_comment_as(&pool, &ana, SentTo::Post(post), "Uno").await;
        assert!(
            matches!(written, Ok(CommentWritten::Stored(_))),
            "{post:?}: {written:?}"
        );
        let_comments_age(&pool, Duration::minutes(1)).await;
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn the_same_comment_sent_twice_at_once_is_stored_once(pool: PgPool) {
    let ana = ana_and_two_posts(&pool).await;
    let comment = with_comment(&pool, &ana, PROBLEM, "¿Dónde?").await;
    let beto = logged_in_member(&pool, "Beto").await;

    for sent_to in [SentTo::Post(PROBLEM), SentTo::Comment(comment)] {
        let before = count(&pool, "comments").await;

        let (one, other) = tokio::join!(
            write_comment_as(&pool, &beto, sent_to, "En la tercera."),
            write_comment_as(&pool, &beto, sent_to, "En la tercera."),
        );

        let (one, other) = (one.unwrap(), other.unwrap());
        assert_eq!(one.comment(), other.comment());
        let repeats = [one, other]
            .iter()
            .filter(|written| matches!(written, CommentWritten::Repeat(_)))
            .count();
        assert_eq!(repeats, 1);
        assert_eq!(count(&pool, "comments").await, before + 1);
    }
}
