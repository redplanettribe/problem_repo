//! The rules of hiding a **Post** and showing it again, the same for a **Problem** and a
//! **Solution** and run here for each, on a freshly migrated Postgres per test: the maintainer's
//! commands, called as the `backend` binary calls them, what they record and what they refuse.
//! What a hide does to the pages of one kind is in `hiding.rs` and `hiding_solutions.rs`, and what
//! the commands log in `hiding_logging.rs`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod common;

use api::{
    PostCommandError, PostToHide, UnreadablePostCommand, hide_post_by_number, post_number_given,
    unhide_post_by_number,
};
use domain::problems::{PostKind, PostNumber};
use sqlx::PgPool;
use time::OffsetDateTime;

use common::{
    Hide, NewProblem, NewSolution, hide_of, hides, with_problem_by_nobody, with_solution_by_nobody,
};

const KINDS: [PostKind; 2] = [PostKind::Problem, PostKind::Solution];

/// Stores the **Problems** numbered 1 to 3 and the **Solutions** numbered 1 and 2, all shown.
async fn posts_of_both_kinds(pool: &PgPool) {
    for n in 1..=3 {
        with_problem_by_nobody(pool, NewProblem::titled(&format!("Problema {n}"))).await;
    }
    for name in ["Mapa", "Cortes"] {
        with_solution_by_nobody(pool, NewSolution::named(name)).await;
    }
}

/// What every **Post** of either kind records of a hide: the **Problems'**, then the
/// **Solutions'**.
async fn every_hide(pool: &PgPool) -> [Vec<Hide>; 2] {
    [
        hides(pool, PostKind::Problem).await,
        hides(pool, PostKind::Solution).await,
    ]
}

/// The **Posts** that are **Hidden**, the **Problems** first.
async fn hidden_posts(pool: &PgPool) -> Vec<PostNumber> {
    let mut hidden = Vec::new();
    for kind in KINDS {
        for (number, hidden_at, ..) in hides(pool, kind).await {
            if hidden_at.is_some() {
                hidden.push(PostNumber { kind, number });
            }
        }
    }
    hidden
}

/// What `hide --number <number> --reason <reason> [--note <note>]` of the kind's command runs.
async fn hide(
    pool: &PgPool,
    post: PostNumber,
    reason: &str,
    note: Option<&str>,
) -> Result<(), PostCommandError> {
    let to_hide = PostToHide::read(post.kind, &post.number.to_string(), reason, note).unwrap();
    hide_post_by_number(pool, &to_hide).await
}

/// What `unhide --number <number>` of the kind's command runs.
async fn unhide(pool: &PgPool, post: PostNumber) -> Result<&'static str, PostCommandError> {
    let post = post_number_given(post.kind, &post.number.to_string()).unwrap();
    unhide_post_by_number(pool, post).await
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_records_when_why_and_the_note_on_that_post_alone(pool: PgPool) {
    posts_of_both_kinds(&pool).await;

    for kind in KINDS {
        let post = PostNumber { kind, number: 2 };
        let before = OffsetDateTime::now_utc();

        hide(&pool, post, "personal-data", Some(" Names a neighbour "))
            .await
            .unwrap();

        let (hidden_at, reason, note) = hide_of(&pool, post).await;
        let hidden_at = hidden_at.unwrap();
        assert!(hidden_at >= before && hidden_at <= OffsetDateTime::now_utc());
        assert_eq!(reason.as_deref(), Some("personal-data"));
        assert_eq!(note.as_deref(), Some("Names a neighbour"));
        // The Post of the other kind with the same number is as it was.
        assert_eq!(hidden_posts(&pool).await, [post]);

        unhide(&pool, post).await.unwrap();
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_takes_each_of_the_four_reasons_and_a_blank_note_is_none(pool: PgPool) {
    posts_of_both_kinds(&pool).await;

    for kind in KINDS {
        let post = PostNumber { kind, number: 1 };
        for reason in ["personal-data", "spam", "offensive-or-illegal", "other"] {
            for no_note in [None, Some("  ")] {
                hide(&pool, post, reason, no_note).await.unwrap();

                let (_, recorded_reason, note) = hide_of(&pool, post).await;
                assert_eq!((recorded_reason.as_deref(), note), (Some(reason), None));

                unhide(&pool, post).await.unwrap();
            }
        }
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unhiding_clears_what_was_recorded_on_that_post_alone_and_says_what_it_was_hidden_for(
    pool: PgPool,
) {
    posts_of_both_kinds(&pool).await;
    let [problem, solution] = [PostNumber::problem(2), PostNumber::solution(2)];

    for (post, other) in [(problem, solution), (solution, problem)] {
        hide(&pool, post, "offensive-or-illegal", Some("Insults"))
            .await
            .unwrap();
        hide(&pool, other, "spam", Some("An ad")).await.unwrap();
        let others_hide = hide_of(&pool, other).await;

        let shown = unhide(&pool, post).await;

        assert_eq!(shown, Ok("offensive-or-illegal"));
        assert_eq!(hide_of(&pool, post).await, (None, None, None));
        assert_eq!(hide_of(&pool, other).await, others_hide);

        unhide(&pool, other).await.unwrap();
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn a_number_no_post_of_the_kind_has_is_said_by_both_commands_and_changes_nothing(
    pool: PgPool,
) {
    posts_of_both_kinds(&pool).await;
    let before = every_hide(&pool).await;

    for (post, message) in [
        (
            PostNumber::problem(7),
            "no Problem has the number 7; nothing changed",
        ),
        // A Problem has the number 3, and no Solution does.
        (
            PostNumber::solution(3),
            "no Solution has the number 3; nothing changed",
        ),
    ] {
        let hidden = hide(&pool, post, "spam", None).await;
        let shown = unhide(&pool, post).await;

        assert_eq!(hidden, Err(PostCommandError::NoPost(post)));
        assert_eq!(shown, Err(PostCommandError::NoPost(post)));
        assert_eq!(hidden.unwrap_err().to_string(), message);
        assert_eq!(every_hide(&pool).await, before);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn hiding_a_hidden_post_says_so_and_keeps_what_was_recorded_first(pool: PgPool) {
    posts_of_both_kinds(&pool).await;

    for (post, message) in [
        (
            PostNumber::problem(2),
            "Problem 2 is already Hidden; nothing changed",
        ),
        (
            PostNumber::solution(1),
            "Solution 1 is already Hidden; nothing changed",
        ),
    ] {
        hide(&pool, post, "spam", Some("An ad")).await.unwrap();
        let first = every_hide(&pool).await;

        let again = hide(&pool, post, "other", Some("Something else")).await;

        assert_eq!(again, Err(PostCommandError::AlreadyHidden(post)));
        assert_eq!(again.unwrap_err().to_string(), message);
        assert_eq!(every_hide(&pool).await, first);
    }
}

#[sqlx::test(migrator = "api::MIGRATOR")]
async fn unhiding_a_post_that_is_not_hidden_says_so_and_changes_nothing(pool: PgPool) {
    posts_of_both_kinds(&pool).await;
    // The one of the other kind with each number is Hidden, which is not mistaken for it.
    for hidden in [PostNumber::solution(2), PostNumber::problem(1)] {
        hide(&pool, hidden, "spam", None).await.unwrap();
    }
    let before = every_hide(&pool).await;

    for (post, message) in [
        (
            PostNumber::problem(2),
            "Problem 2 is not Hidden; nothing changed",
        ),
        (
            PostNumber::solution(1),
            "Solution 1 is not Hidden; nothing changed",
        ),
    ] {
        let shown = unhide(&pool, post).await;

        assert_eq!(shown, Err(PostCommandError::NotHidden(post)));
        assert_eq!(shown.unwrap_err().to_string(), message);
        assert_eq!(every_hide(&pool).await, before);
    }
}

#[test]
fn hiding_for_a_reason_that_is_not_one_of_the_four_is_refused() {
    for kind in KINDS {
        for reason in ["", "abuse", "Spam", "personal_data", " spam"] {
            assert_eq!(
                PostToHide::read(kind, "1", reason, None),
                Err(UnreadablePostCommand::UnknownReason(
                    kind,
                    reason.to_owned()
                )),
                "{kind:?} {reason:?}"
            );
        }
    }
    for (kind, message) in [
        (
            PostKind::Problem,
            "`abuse` is not a reason to hide a Problem; give one of personal-data, spam, \
             offensive-or-illegal or other",
        ),
        (
            PostKind::Solution,
            "`abuse` is not a reason to hide a Solution; give one of personal-data, spam, \
             offensive-or-illegal or other",
        ),
    ] {
        let unknown = UnreadablePostCommand::UnknownReason(kind, "abuse".to_owned());
        assert_eq!(unknown.to_string(), message);
    }
}

#[test]
fn a_number_not_written_as_an_address_writes_it_is_refused() {
    for kind in KINDS {
        for number in [
            "",
            "0",
            "01",
            "-1",
            "+1",
            "1.5",
            "abc",
            "99999999999999999999",
        ] {
            let not_a_number = UnreadablePostCommand::NotANumber(kind, number.to_owned());
            assert_eq!(
                post_number_given(kind, number),
                Err(not_a_number.clone()),
                "{kind:?} {number:?}"
            );
            assert_eq!(
                PostToHide::read(kind, number, "spam", None),
                Err(not_a_number),
                "{kind:?} {number:?}"
            );
        }
    }
    for (kind, message) in [
        (
            PostKind::Problem,
            "`01` is not a Problem's number; write it as its address does, such as 12",
        ),
        (
            PostKind::Solution,
            "`01` is not a Solution's number; write it as its address does, such as 12",
        ),
    ] {
        let not_a_number = UnreadablePostCommand::NotANumber(kind, "01".to_owned());
        assert_eq!(not_a_number.to_string(), message);
    }
}
