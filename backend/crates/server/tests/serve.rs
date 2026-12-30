//! Tests of the `backend` binary itself: what `serve` refuses to start with, the image store,
//! the bucket's variables and the hosts of **Repositories** among it, and what `operator
//! email-test` does without SES, the `report` command a date it cannot read, the `problem`
//! commands a number or a reason they cannot read and `problem remove` no reason, the `solution`
//! commands a number, a reason or a date they cannot read, the `comment` ones a number, a reason, a
//! date, an option or a list they cannot read, the `member
//! block` command a reason or a date it cannot read, the `login unblock` command an address it
//! cannot read, `image remove` a key missing or one it cannot read, `member remove-avatar` no
//! **Username**, `image reconcile` any argument at all, and the `tag` commands a word that
//! cannot be a **Tag** or an argument missing. One test gives the binary a database, a fresh one
//! holding the dev seed: what `member remove-votes` removes and logs.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

use sqlx::{ConnectOptions as _, PgPool};

/// Runs `backend serve` with only the variables in `env`. The configuration is read before the
/// database is reached or the port bound, so a refused start needs neither.
fn serve(env: &[(&str, &str)]) -> Output {
    backend(&["serve"], env)
}

/// Runs `backend` with `arguments` and only the variables in `env`.
fn backend(arguments: &[&str], env: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_backend"))
        .args(arguments)
        .env_clear()
        .envs(env.iter().copied())
        .output()
        .unwrap()
}

/// Runs `backend` with `arguments`, no variable at all and `input` on its standard input.
fn backend_given(arguments: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_backend"))
        .args(arguments)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Taken, so that it is closed once written and the command reads its end.
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).unwrap();
    drop(stdin);
    child.wait_with_output().unwrap()
}

const DATABASE_URL: (&str, &str) = (
    "DATABASE_URL",
    "postgres://postgres:postgres@127.0.0.1:1/problem_repo",
);

#[test]
fn serve_refuses_to_start_without_public_origin() {
    let output = serve(&[DATABASE_URL]);

    assert!(!output.status.success());
    let log = String::from_utf8(output.stdout).unwrap();
    assert!(log.contains("PUBLIC_ORIGIN must be set"), "{log}");
}

#[test]
fn serve_refuses_to_start_when_public_origin_is_not_an_origin() {
    for value in [
        "",
        "localhost:3000",
        "https://example.org/",
        "https://example.org/path",
    ] {
        let output = serve(&[DATABASE_URL, ("PUBLIC_ORIGIN", value)]);

        assert!(!output.status.success(), "{value:?}");
        let log = String::from_utf8(output.stdout).unwrap();
        assert!(log.contains("PUBLIC_ORIGIN is not an origin"), "{log}");
        assert_eq!(log.matches("not an origin").count(), 1, "{log}");
    }
}

const PUBLIC_ORIGIN: (&str, &str) = ("PUBLIC_ORIGIN", "http://localhost:3000");

/// Every variable the SES sender needs, with values no AWS account knows.
const SES_VARIABLES: [(&str, &str); 7] = [
    ("AWS_REGION", "us-east-1"),
    ("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE"),
    ("AWS_SECRET_ACCESS_KEY", "not-a-real-secret"),
    ("LOGIN_EMAIL_FROM", "codigo@login.example.test"),
    ("SES_CONFIGURATION_SET", "login"),
    ("OPERATOR_EMAIL_FROM", "avisos@login.example.test"),
    ("OPERATOR_EMAIL_TO", "privacy@example.test"),
];

/// The key of the block list, plainly not a secret.
const BLOCK_LIST_KEY: (&str, &str) = ("BLOCK_LIST_KEY", "not-a-secret-block-list-key");

/// The image store of the local stack, in a directory `serve` never reaches before the database
/// stops it.
const DIRECTORY_STORE: [(&str, &str); 2] = [
    ("IMAGE_STORE", "directory"),
    ("IMAGE_STORE_DIRECTORY", "/srv/images"),
];

/// Every variable `serve` reads before the image store's, with the log sender.
const ALL_BUT_THE_IMAGE_STORE: [(&str, &str); 4] = [
    DATABASE_URL,
    PUBLIC_ORIGIN,
    ("LOGIN_CODE_SENDER", "log"),
    BLOCK_LIST_KEY,
];

fn log_of(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn serve_refuses_to_start_without_a_login_code_sender() {
    let output = serve(&[DATABASE_URL, PUBLIC_ORIGIN]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(log.contains("LOGIN_CODE_SENDER must be set"), "{log}");
}

#[test]
fn serve_refuses_to_start_with_a_login_code_sender_it_does_not_know() {
    for value in ["", "recording", "SES", "smtp"] {
        let output = serve(&[DATABASE_URL, PUBLIC_ORIGIN, ("LOGIN_CODE_SENDER", value)]);

        assert!(!output.status.success(), "{value:?}");
        let log = log_of(&output);
        assert!(
            log.contains("LOGIN_CODE_SENDER must be `log` or `ses`"),
            "{log}"
        );
    }
}

#[test]
fn serve_refuses_to_start_with_the_ses_sender_when_one_of_its_variables_is_missing() {
    for (missing, _) in SES_VARIABLES {
        let mut env = vec![DATABASE_URL, PUBLIC_ORIGIN, ("LOGIN_CODE_SENDER", "ses")];
        env.extend(SES_VARIABLES.iter().filter(|(name, _)| *name != missing));

        let output = serve(&env);

        assert!(!output.status.success(), "{missing}");
        let log = log_of(&output);
        assert!(log.contains(&format!("{missing} must be set")), "{log}");
    }
}

#[test]
fn serve_refuses_to_start_with_the_ses_sender_when_one_of_its_variables_is_empty() {
    for (empty, _) in SES_VARIABLES {
        let mut env = vec![DATABASE_URL, PUBLIC_ORIGIN, ("LOGIN_CODE_SENDER", "ses")];
        env.extend(
            SES_VARIABLES
                .iter()
                .map(|(name, value)| (*name, if *name == empty { "" } else { *value })),
        );

        let output = serve(&env);

        assert!(!output.status.success(), "{empty}");
        let log = log_of(&output);
        assert!(log.contains(&format!("{empty} must be set")), "{log}");
    }
}

#[test]
fn serve_refuses_to_start_with_the_ses_sender_in_a_region_that_names_no_endpoint() {
    let mut env = vec![DATABASE_URL, PUBLIC_ORIGIN, ("LOGIN_CODE_SENDER", "ses")];
    env.extend(SES_VARIABLES.iter().skip(1));
    env.push(("AWS_REGION", "us-east-1.example.org/"));
    env.push(BLOCK_LIST_KEY);
    env.extend(DIRECTORY_STORE);

    let output = serve(&env);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("AWS_REGION is not the name of an AWS region"),
        "{log}"
    );
}

#[test]
fn serve_refuses_to_start_without_the_block_list_key_whichever_the_sender() {
    for sender in ["log", "ses"] {
        let mut env = vec![DATABASE_URL, PUBLIC_ORIGIN, ("LOGIN_CODE_SENDER", sender)];
        env.extend(SES_VARIABLES);

        let output = serve(&env);

        assert!(!output.status.success(), "{sender}");
        let log = log_of(&output);
        assert!(log.contains("BLOCK_LIST_KEY must be set"), "{log}");
    }
}

#[test]
fn serve_refuses_to_start_with_an_empty_block_list_key() {
    let output = serve(&[
        DATABASE_URL,
        PUBLIC_ORIGIN,
        ("LOGIN_CODE_SENDER", "log"),
        ("BLOCK_LIST_KEY", ""),
    ]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(log.contains("BLOCK_LIST_KEY must be set"), "{log}");
}

/// Past the configuration, `serve` reaches for the database, which these tests do not have.
fn assert_only_the_database_stopped_it(output: &Output) {
    assert!(!output.status.success());
    let log = log_of(output);
    assert!(log.contains("the database schema check failed"), "{log}");
    assert!(!log.contains("must be set"), "{log}");
}

#[test]
fn the_log_sender_needs_none_of_the_ses_variables() {
    let mut env = ALL_BUT_THE_IMAGE_STORE.to_vec();
    env.extend(DIRECTORY_STORE);

    let output = serve(&env);

    assert_only_the_database_stopped_it(&output);
}

#[test]
fn serve_refuses_to_start_without_an_image_store() {
    let output = serve(&ALL_BUT_THE_IMAGE_STORE);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(log.contains("IMAGE_STORE must be set"), "{log}");
}

#[test]
fn serve_refuses_to_start_with_an_image_store_it_does_not_know() {
    // `memory` is the tests' store, which no variable names.
    for value in ["", "memory", "Bucket", "Directory", "s3"] {
        let mut env = ALL_BUT_THE_IMAGE_STORE.to_vec();
        env.extend([
            ("IMAGE_STORE", value),
            ("IMAGE_STORE_DIRECTORY", "/srv/images"),
        ]);

        let output = serve(&env);

        assert!(!output.status.success(), "{value:?}");
        let log = log_of(&output);
        assert!(
            log.contains("IMAGE_STORE must be `directory` or `bucket`"),
            "{value:?}: {log}"
        );
    }
}

#[test]
fn serve_refuses_to_start_with_the_directory_store_and_no_directory() {
    let mut missing = ALL_BUT_THE_IMAGE_STORE.to_vec();
    missing.push(("IMAGE_STORE", "directory"));
    let mut empty = missing.clone();
    empty.push(("IMAGE_STORE_DIRECTORY", ""));

    for env in [missing, empty] {
        let output = serve(&env);

        assert!(!output.status.success(), "{env:?}");
        let log = log_of(&output);
        assert!(log.contains("IMAGE_STORE_DIRECTORY must be set"), "{log}");
    }
}

/// Runs `serve` with every variable it requires, the directory store and `selector`.
fn serve_with_repository_hosts(selector: Option<&str>) -> Output {
    let mut env = ALL_BUT_THE_IMAGE_STORE.to_vec();
    env.extend(DIRECTORY_STORE);
    env.extend(selector.map(|value| ("REPOSITORY_HOSTS", value)));

    serve(&env)
}

#[test]
fn serve_refuses_to_start_with_repository_hosts_it_does_not_know() {
    for value in ["", "Live", "SAMPLE", "fake", "github.com"] {
        let output = serve_with_repository_hosts(Some(value));

        assert!(!output.status.success(), "{value:?}");
        let log = log_of(&output);
        assert!(
            log.contains(&format!(
                "REPOSITORY_HOSTS must be `live` or `sample`, not `{value}`"
            )),
            "{value:?}: {log}"
        );
        assert!(!log.contains("the database schema check"), "{log}");
    }
}

#[test]
fn serve_asks_the_live_hosts_unless_the_sample_is_selected() {
    for (selector, selected) in [
        (None, "live"),
        (Some("live"), "live"),
        (Some("sample"), "sample"),
    ] {
        let output = serve_with_repository_hosts(selector);

        assert_only_the_database_stopped_it(&output);
        let log = log_of(&output);
        assert!(
            log.contains(&format!(r#""repository_hosts":"{selected}""#)),
            "{selector:?}: {log}"
        );
    }
}

/// Every variable the bucket store needs, with values no bucket knows.
const BUCKET_VARIABLES: [(&str, &str); 4] = [
    (
        "IMAGE_STORE_ENDPOINT",
        "https://0123456789abcdef0123456789abcdef.r2.cloudflarestorage.com",
    ),
    ("IMAGE_STORE_BUCKET", "problem_repo-images-ab12c"),
    (
        "IMAGE_STORE_ACCESS_KEY_ID",
        "0123456789abcdef0123456789abcdef",
    ),
    (
        "IMAGE_STORE_SECRET_ACCESS_KEY",
        "not-a-real-secret-of-the-bucket",
    ),
];

/// Every variable `serve` reads, with the bucket store and the bucket's variables `with`.
fn with_the_bucket_store<'a>(
    with: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Vec<(&'a str, &'a str)> {
    let mut env = ALL_BUT_THE_IMAGE_STORE.to_vec();
    env.push(("IMAGE_STORE", "bucket"));
    env.extend(with);
    env
}

#[test]
fn serve_refuses_to_start_with_the_bucket_store_when_one_of_its_variables_is_missing() {
    for (missing, _) in BUCKET_VARIABLES {
        let env = with_the_bucket_store(
            BUCKET_VARIABLES
                .into_iter()
                .filter(|(name, _)| *name != missing),
        );

        let output = serve(&env);

        assert!(!output.status.success(), "{missing}");
        let log = log_of(&output);
        assert!(log.contains(&format!("{missing} must be set")), "{log}");
    }
}

#[test]
fn serve_refuses_to_start_with_the_bucket_store_when_one_of_its_variables_is_empty() {
    for (empty, _) in BUCKET_VARIABLES {
        let env = with_the_bucket_store(
            BUCKET_VARIABLES
                .into_iter()
                .map(|(name, value)| (name, if name == empty { "" } else { value })),
        );

        let output = serve(&env);

        assert!(!output.status.success(), "{empty}");
        let log = log_of(&output);
        assert!(log.contains(&format!("{empty} must be set")), "{log}");
    }
}

#[test]
fn serve_refuses_to_start_with_the_bucket_store_at_an_endpoint_that_is_not_an_https_origin() {
    let env = with_the_bucket_store(BUCKET_VARIABLES.into_iter().map(|(name, value)| {
        if name == "IMAGE_STORE_ENDPOINT" {
            (
                name,
                "http://0123456789abcdef0123456789abcdef.r2.cloudflarestorage.com",
            )
        } else {
            (name, value)
        }
    }));

    let output = serve(&env);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("IMAGE_STORE_ENDPOINT is not an https:// origin"),
        "{log}"
    );
}

#[test]
fn the_bucket_store_starts_with_every_one_of_its_variables_and_logs_no_secret() {
    let output = serve(&with_the_bucket_store(BUCKET_VARIABLES));

    assert_only_the_database_stopped_it(&output);
    assert!(
        !log_of(&output).contains("not-a-real-secret-of-the-bucket"),
        "{}",
        log_of(&output)
    );
}

#[test]
fn the_ses_sender_starts_with_every_one_of_its_variables() {
    let mut env = vec![DATABASE_URL, PUBLIC_ORIGIN, ("LOGIN_CODE_SENDER", "ses")];
    env.extend(SES_VARIABLES);
    env.push(BLOCK_LIST_KEY);
    env.extend(DIRECTORY_STORE);

    let output = serve(&env);

    assert_only_the_database_stopped_it(&output);
    let log = log_of(&output);
    assert!(!log.contains("not-a-real-secret"), "{log}");
    assert!(!log.contains(BLOCK_LIST_KEY.1), "{log}");
}

#[test]
fn the_email_test_with_the_log_sender_writes_the_email_to_the_log() {
    let output = backend(&["operator", "email-test"], &[("LOGIN_CODE_SENDER", "log")]);

    let log = log_of(&output);
    assert!(output.status.success(), "{log}");
    assert!(log.contains("an email to the Operator"), "{log}");
    assert!(log.contains("Prueba del correo al Operador"), "{log}");
    assert!(log.contains("Este es un correo de prueba"), "{log}");
}

#[test]
fn the_email_test_with_the_ses_sender_refuses_to_run_without_an_operator_address() {
    for missing in ["OPERATOR_EMAIL_FROM", "OPERATOR_EMAIL_TO"] {
        let mut env = vec![("LOGIN_CODE_SENDER", "ses")];
        env.extend(SES_VARIABLES.iter().filter(|(name, _)| *name != missing));

        let output = backend(&["operator", "email-test"], &env);

        assert!(!output.status.success(), "{missing}");
        let log = log_of(&output);
        assert!(log.contains(&format!("{missing} must be set")), "{log}");
    }
}

#[test]
fn an_operator_command_it_does_not_know_is_refused() {
    let output = backend(&["operator", "email"], &[("LOGIN_CODE_SENDER", "log")]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(log.contains("unknown `operator` command"), "{log}");
}

#[test]
fn report_list_refuses_a_date_it_cannot_read_before_it_connects_to_anything() {
    let output = backend(&["report", "list", "--since", "01/12/2026"], &[]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("`01/12/2026` is not a date; write it as YYYY-MM-DD, such as 2026-12-01"),
        "{log}"
    );
}

#[test]
fn a_report_command_it_does_not_know_is_refused() {
    let output = backend(&["report", "lists"], &[]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(log.contains("unknown `report` command"), "{log}");
}

#[test]
fn problem_hide_refuses_a_reason_it_does_not_know_before_it_connects_to_anything() {
    let output = backend(
        &["problem", "hide", "--number", "3", "--reason", "abuse"],
        &[],
    );

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains(
            "`abuse` is not a reason to hide a Problem; give one of personal-data, spam, \
             offensive-or-illegal or other"
        ),
        "{log}"
    );
}

#[test]
fn problem_commands_refuse_a_number_they_cannot_read_before_they_connect_to_anything() {
    for arguments in [
        &["problem", "hide", "--number", "03", "--reason", "spam"][..],
        &["problem", "unhide", "--number", "03"][..],
        &["problem", "remove", "--number", "03", "--reason", "spam"][..],
    ] {
        let output = backend(arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(
            log.contains("`03` is not a Problem's number; write it as its address does"),
            "{log}"
        );
    }
}

#[test]
fn a_problem_command_it_does_not_know_is_refused_with_the_usage_line() {
    for arguments in [
        &["problem", "hide", "--number", "3"][..],
        &["problem", "erase", "--number", "3", "--reason", "spam"][..],
    ] {
        let output = backend(arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(log.contains("unknown `problem` command"), "{log}");
        assert!(
            log.contains("|problem remove --number <n> --reason <category>"),
            "{log}"
        );
        assert!(
            log.contains("|problem removals --since <date>|problem reapply-removals"),
            "{log}"
        );
    }
}

#[test]
fn problem_removals_refuses_a_date_it_cannot_read_before_it_connects_to_anything() {
    let output = backend(&["problem", "removals", "--since", "01/12/2026"], &[]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("`01/12/2026` is not a date; write it as YYYY-MM-DD, such as 2026-12-01"),
        "{log}"
    );
}

#[test]
fn problem_removals_without_a_date_is_refused_with_the_usage_line() {
    let output = backend(&["problem", "removals"], &[]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(log.contains("unknown `problem` command"), "{log}");
}

#[test]
fn problem_remove_without_a_reason_is_refused_before_it_connects_to_anything() {
    for arguments in [
        &["problem", "remove", "--number", "3"][..],
        &["problem", "remove", "--number", "3", "--reason"][..],
    ] {
        let output = backend(arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(log.contains("unknown `problem` command"), "{log}");
    }
}

#[test]
fn problem_remove_refuses_a_reason_it_does_not_know_before_it_connects_to_anything() {
    let output = backend(
        &["problem", "remove", "--number", "3", "--reason", "abuse"],
        &[],
    );

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains(
            "`abuse` is not a reason to remove a Problem; give one of personal-data, spam, \
             offensive-or-illegal or other"
        ),
        "{log}"
    );
}

#[test]
fn solution_hide_refuses_a_reason_it_does_not_know_before_it_connects_to_anything() {
    let output = backend(
        &["solution", "hide", "--number", "3", "--reason", "abuse"],
        &[],
    );

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains(
            "`abuse` is not a reason to hide a Solution; give one of personal-data, spam, \
             offensive-or-illegal or other"
        ),
        "{log}"
    );
}

#[test]
fn solution_commands_refuse_a_number_they_cannot_read_before_they_connect_to_anything() {
    for arguments in [
        &["solution", "hide", "--number", "03", "--reason", "spam"][..],
        &["solution", "unhide", "--number", "03"][..],
        &["solution", "remove", "--number", "03", "--reason", "spam"][..],
        &[
            "solution",
            "stop-addressing",
            "--number",
            "03",
            "--problem",
            "4",
        ][..],
    ] {
        let output = backend(arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(
            log.contains("`03` is not a Solution's number; write it as its address does"),
            "{log}"
        );
    }
}

#[test]
fn solution_remove_refuses_a_reason_it_does_not_know_before_it_connects_to_anything() {
    let output = backend(
        &["solution", "remove", "--number", "3", "--reason", "abuse"],
        &[],
    );

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains(
            "`abuse` is not a reason to remove a Solution; give one of personal-data, spam, \
             offensive-or-illegal or other"
        ),
        "{log}"
    );
}

#[test]
fn solution_removals_refuses_a_date_it_cannot_read_before_it_connects_to_anything() {
    let output = backend(&["solution", "removals", "--since", "01/12/2026"], &[]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("`01/12/2026` is not a date; write it as YYYY-MM-DD, such as 2026-12-01"),
        "{log}"
    );
}

#[test]
fn solution_stop_addressing_refuses_a_problem_it_cannot_read_before_it_connects_to_anything() {
    let output = backend(
        &[
            "solution",
            "stop-addressing",
            "--number",
            "3",
            "--problem",
            "dos",
        ],
        &[],
    );

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("`dos` is not a Problem's number; write it as its address does"),
        "{log}"
    );
}

#[test]
fn a_solution_command_it_does_not_know_is_refused_with_the_usage_line() {
    for arguments in [
        &["solution"][..],
        &["solution", "hide", "--number", "3"][..],
        &["solution", "erase", "--number", "3", "--reason", "spam"][..],
        &["solution", "remove", "--number", "3"][..],
        &["solution", "remove", "--number", "3", "--reason"][..],
        &["solution", "removals"][..],
        &["solution", "stop-addressing", "--number", "3"][..],
    ] {
        let output = backend(arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(log.contains("unknown `solution` command"), "{log}");
        assert!(
            log.contains(
                "|solution hide --number <n> --reason <category> [--note <text>]\
                 |solution unhide --number <n>|solution remove --number <n> --reason <category>\
                 |solution removals --since <date>|solution reapply-removals\
                 |solution stop-addressing --number <n> --problem <n>"
            ),
            "{log}"
        );
    }
}

#[test]
fn comment_remove_refuses_a_number_or_a_reason_it_cannot_read_before_it_connects_to_anything() {
    for (number, reason, refusal) in [
        (
            "03",
            "spam",
            "`03` is not a Comment's number; write it as its address does",
        ),
        (
            "3",
            "abuse",
            "`abuse` is not a reason to remove a Comment; give one of personal-data, spam, \
             offensive-or-illegal or other",
        ),
    ] {
        for options in [&[][..], &["--with-replies"][..]] {
            let command = ["comment", "remove", "--number", number, "--reason", reason];
            let output = backend(&[&command[..], options].concat(), &[]);

            assert!(!output.status.success());
            let log = log_of(&output);
            assert!(log.contains(refusal), "{log}");
        }
    }
}

#[test]
fn comment_hide_and_unhide_refuse_what_they_cannot_read_before_they_connect_to_anything() {
    let not_a_number = "`03` is not a Comment's number; write it as its address does";
    let not_a_reason = "`abuse` is not a reason to hide a Comment; give one of personal-data, \
                        spam, offensive-or-illegal or other";
    let hide = |number, reason| vec!["comment", "hide", "--number", number, "--reason", reason];
    for (command, options, refusal) in [
        (
            hide("03", "spam"),
            vec![
                vec![],
                vec!["--note", "Third ad"],
                vec!["--note", "Third ad", "--with-replies"],
            ],
            not_a_number,
        ),
        (
            hide("3", "abuse"),
            vec![
                vec![],
                vec!["--with-replies"],
                vec!["--with-replies", "--note", "Third ad"],
            ],
            not_a_reason,
        ),
        (
            vec!["comment", "unhide", "--number", "03"],
            vec![vec![], vec!["--with-replies"]],
            not_a_number,
        ),
    ] {
        for options in options {
            let arguments = [&command[..], &options[..]].concat();
            let output = backend(&arguments, &[]);

            assert!(!output.status.success(), "{arguments:?}");
            let log = log_of(&output);
            assert!(log.contains(refusal), "{arguments:?}: {log}");
        }
    }
}

#[test]
fn comment_removals_refuses_a_date_it_cannot_read_before_it_connects_to_anything() {
    let output = backend(&["comment", "removals", "--since", "01/12/2026"], &[]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("`01/12/2026` is not a date; write it as YYYY-MM-DD, such as 2026-12-01"),
        "{log}"
    );
}

#[test]
fn comment_reapply_removals_refuses_any_other_list_before_it_connects_to_anything() {
    for (line, kept_out) in [
        ("1 2026-12-02T11:30:00Z", "11:30"),
        ("solution 1 2026-12-02T11:30:00Z spam", "11:30"),
        (
            "0198c3a0-0000-7000-8000-000000000001 2026-12-02T11:30:00Z",
            "0198c3a0",
        ),
    ] {
        let list = format!("comment 2 2026-12-02T11:30:00Z\n{line}\n");
        let output = backend_given(&["comment", "reapply-removals"], &list);

        assert!(!output.status.success(), "{line}");
        let log = log_of(&output);
        assert!(
            log.contains("line 2 of the list of removals is not the word `comment`, a Comment's"),
            "{log}"
        );
        assert!(!log.contains(kept_out), "{log}");
    }
}

#[test]
fn a_comment_command_it_does_not_know_is_refused_with_the_usage_line() {
    let remove = ["comment", "remove", "--number", "3", "--reason", "spam"];
    for (arguments, refusal) in [
        (vec!["comment"], "unknown `comment` command"),
        (remove[..4].to_vec(), "unknown `comment` command"),
        (remove[..5].to_vec(), "unknown `comment` command"),
        (
            [&remove[..], &["--replies"][..]].concat(),
            "unknown `comment remove` option",
        ),
        (
            vec!["comment", "hide", "--number", "3"],
            "unknown `comment` command",
        ),
        (
            vec![
                "comment", "hide", "--number", "3", "--reason", "spam", "--note",
            ],
            "unknown `comment hide` option",
        ),
        (vec!["comment", "unhide"], "unknown `comment` command"),
        (vec!["comment", "removals"], "unknown `comment` command"),
        (
            vec!["comment", "reapply-removals", "--since", "2026-12-01"],
            "unknown `comment` command",
        ),
        (
            vec!["comment", "unhide", "--number", "3", "--replies"],
            "unknown `comment unhide` option",
        ),
    ] {
        let output = backend(&arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(log.contains(refusal), "{log}");
        assert!(
            log.contains(
                "|comment hide --number <n> --reason <category> [--note <text>] [--with-replies]\
                 |comment unhide --number <n> [--with-replies]\
                 |comment remove --number <n> --reason <category> [--with-replies]\
                 |comment removals --since <date>|comment reapply-removals"
            ),
            "{log}"
        );
    }
}

#[test]
fn member_block_refuses_a_reason_it_does_not_know_before_it_connects_to_anything() {
    let output = backend(
        &["member", "block", "--username", "ana", "--reason", "abuse"],
        &[],
    );

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains(
            "`abuse` is not a reason to block a Member; give one of personal-data, spam, \
             offensive-or-illegal or other"
        ),
        "{log}"
    );
}

#[test]
fn member_block_refuses_a_date_it_cannot_read_before_it_connects_to_anything() {
    let output = backend(
        &[
            "member",
            "block",
            "--username",
            "ana",
            "--reason",
            "spam",
            "--until",
            "01/03/2027",
        ],
        &[],
    );

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("`01/03/2027` is not a date; write it as YYYY-MM-DD, such as 2026-12-01"),
        "{log}"
    );
}

#[test]
fn member_block_reads_hide_posts_before_or_after_the_date_before_it_connects_to_anything() {
    let given = ["--username", "ana", "--reason", "spam"];
    for options in [
        ["--hide-posts", "--until", "01/03/2027"],
        ["--until", "01/03/2027", "--hide-posts"],
    ] {
        let arguments = [&["member", "block"][..], &given, &options].concat();
        let output = backend(&arguments, &[]);

        assert!(!output.status.success());
        let log = log_of(&output);
        assert!(
            log.contains("`01/03/2027` is not a date; write it as YYYY-MM-DD, such as 2026-12-01"),
            "{options:?}: {log}"
        );
    }
}

#[test]
fn member_block_with_an_option_it_does_not_know_is_refused() {
    for options in [
        &["--hide"][..],
        &["--hide-posts", "--hide-posts"],
        &["--until"],
    ] {
        let arguments = [
            &["member", "block", "--username", "ana", "--reason", "abuse"][..],
            options,
        ]
        .concat();
        let output = backend(&arguments, &[]);

        assert!(!output.status.success());
        let log = log_of(&output);
        assert!(
            log.contains("unknown `member block` option"),
            "{options:?}: {log}"
        );
    }
}

#[test]
fn member_leave_with_an_option_it_does_not_know_is_refused_before_it_connects_to_anything() {
    for options in [
        &["--remove-comment"][..],
        &["--remove-comments", "--remove-comments"],
        &["--remove-comments", "yes"],
    ] {
        let arguments = [&["member", "leave", "--username", "ana"][..], options].concat();
        let output = backend(&arguments, &[]);

        assert!(!output.status.success());
        let log = log_of(&output);
        assert!(
            log.contains("unknown `member leave` option"),
            "{options:?}: {log}"
        );
        assert!(
            log.contains("|member leave --username <name> [--remove-comments]|"),
            "{log}"
        );
    }
}

#[test]
fn a_member_block_without_a_reason_is_refused() {
    let output = backend(&["member", "block", "--username", "ana"], &[]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(log.contains("unknown `member` command"), "{log}");
}

#[test]
fn a_member_command_it_does_not_know_is_refused_with_a_usage_that_names_remove_votes() {
    for arguments in [
        ["member", "remove-vote", "--username", "ana"],
        ["member", "remove-votes", "--name", "ana"],
    ] {
        let output = backend(&arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(log.contains("unknown `member` command"), "{log}");
        assert!(
            log.contains("|member remove-votes --username <name>|"),
            "{log}"
        );
    }
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn member_leave_removes_the_comments_when_asked_and_member_departures_says_of_which_leave(
    pool: PgPool,
) {
    let database_url = pool.connect_options().to_url_lossy().to_string();
    let mut env = vec![
        ("DATABASE_URL", database_url.as_str()),
        PUBLIC_ORIGIN,
        ("LOGIN_CODE_SENDER", "log"),
        BLOCK_LIST_KEY,
    ];
    env.extend(DIRECTORY_STORE);
    let run = |arguments: &[&str]| {
        let output = backend(arguments, &env);
        let log = log_of(&output);
        assert!(output.status.success(), "{log}");
        log
    };
    let written_by = async |name: &str| -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM comments JOIN members ON members.id = posted_by
             WHERE username = $1",
        )
        .bind(name)
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    let by_nobody = async || -> i64 {
        sqlx::query_scalar(
            "SELECT count(*) FROM comments WHERE posted_by IS NULL AND text IS NOT NULL",
        )
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    let recorded = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM removed_comments")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let (vecinas, tenderas) = (written_by("vecina").await, written_by("tendera").await);
    assert!(vecinas > 0 && tenderas > 0);
    let texts: Vec<String> = sqlx::query_scalar("SELECT text FROM comments WHERE text IS NOT NULL")
        .fetch_all(&pool)
        .await
        .unwrap();
    let (nobodys, records) = (by_nobody().await, recorded().await);

    let removing = run(&[
        "member",
        "leave",
        "--username",
        "vecina",
        "--remove-comments",
    ]);
    assert_eq!(by_nobody().await, nobodys);
    assert_eq!(recorded().await, records + vecinas);
    let staying = run(&["member", "leave", "--username", "tendera"]);
    assert_eq!(by_nobody().await, nobodys + tenderas);
    assert_eq!(recorded().await, records + vecinas);

    for (log, name, removed) in [(removing, "vecina", true), (staying, "tendera", false)] {
        assert!(log.contains("the Member left the site"), "{log}");
        let choice = format!(r#""comments_removed":{removed}"#);
        assert!(log.contains(&choice), "{log}");
        assert!(!log.contains(name), "{log}");
        assert!(!texts.iter().any(|text| log.contains(text)), "{log}");
    }
    let list = run(&["member", "departures"]);
    let words: Vec<_> = list.lines().map(|line| line.split(' ').nth(2)).collect();
    assert_eq!(words, [Some("comments"), None], "{list}");
}

#[sqlx::test(
    migrator = "api::MIGRATOR",
    fixtures(path = "../../../seeds", scripts("dev"))
)]
async fn member_remove_votes_removes_those_on_every_kind_and_logs_how_many_on_each(pool: PgPool) {
    let database_url = pool.connect_options().to_url_lossy().to_string();
    let mut env = vec![
        ("DATABASE_URL", database_url.as_str()),
        PUBLIC_ORIGIN,
        ("LOGIN_CODE_SENDER", "log"),
        BLOCK_LIST_KEY,
    ];
    env.extend(DIRECTORY_STORE);
    let run = |arguments: &[&str]| {
        let output = backend(arguments, &env);
        let log = log_of(&output);
        assert!(output.status.success(), "{log}");
        log
    };
    // The seed's `vecina` voted for the Problems 1 and 4 and the Solutions 4, 12 and 20. Here she
    // votes on every Comment too, Hidden ones included.
    sqlx::query(
        "INSERT INTO comment_votes (comment_id, member_id, cast_at)
         SELECT comments.id, members.id, now() FROM comments, members
         WHERE text IS NOT NULL AND username = 'vecina'
         ON CONFLICT DO NOTHING",
    )
    .execute(&pool)
    .await
    .unwrap();
    let on_comments: i64 =
        sqlx::query_scalar("SELECT count(*) FROM comments WHERE text IS NOT NULL")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_ne!(on_comments, 0);
    run(&[
        "member",
        "block",
        "--username",
        "vecina",
        "--reason",
        "spam",
    ]);

    let removed = run(&["member", "remove-votes", "--username", "vecina"]);
    let again = run(&["member", "remove-votes", "--username", "vecina"]);

    assert!(
        removed.contains("the Member's Votes are removed"),
        "{removed}"
    );
    assert!(removed.contains(r#""votes_removed":2"#), "{removed}");
    assert!(
        removed.contains(r#""solution_votes_removed":3"#),
        "{removed}"
    );
    assert!(
        removed.contains(&format!(r#""comment_votes_removed":{on_comments}"#)),
        "{removed}"
    );
    assert!(
        again.contains("the Member held no Votes; nothing changed"),
        "{again}"
    );
    assert!(again.contains(r#""votes_removed":0"#), "{again}");
    assert!(again.contains(r#""solution_votes_removed":0"#), "{again}");
    assert!(again.contains(r#""comment_votes_removed":0"#), "{again}");
    let left: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM votes JOIN members ON id = member_id
                 WHERE username = 'vecina')
              + (SELECT count(*) FROM solution_votes JOIN members ON id = member_id
                 WHERE username = 'vecina')
              + (SELECT count(*) FROM comment_votes JOIN members ON id = member_id
                 WHERE username = 'vecina')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn login_unblock_refuses_what_is_not_an_email_address_before_it_connects_to_anything() {
    let output = backend(&["login", "unblock", "--email", "ana"], &[]);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("`ana` is not an email address; give the address the person logged in with"),
        "{log}"
    );
}

#[test]
fn a_login_command_it_does_not_know_is_refused() {
    for arguments in [
        ["login", "unblock", "--username", "ana"],
        ["login", "block", "--email", "ana@correo.com"],
    ] {
        let output = backend(&arguments, &[]);

        assert!(!output.status.success());
        let log = log_of(&output);
        assert!(log.contains("unknown `login` command"), "{log}");
    }
}

#[test]
fn image_remove_refuses_what_is_not_a_key_before_it_connects_to_anything() {
    for key in [
        "0123456789ABCDEF0123456789ABCDEF",
        "0123456789abcdef0123456789abcde",
        "0123456789abcdef0123456789abcdef/1600.jpg",
        "../avatars/0123456789abcdef0123456789abcdef",
    ] {
        let output = backend(&["image", "remove", "--key", key], &[]);

        assert!(!output.status.success(), "{key}");
        let log = log_of(&output);
        assert!(
            log.contains(&format!("`{key}` is not an Image's key")),
            "{key}: {log}"
        );
    }
}

#[test]
fn image_remove_without_a_key_is_refused_with_the_usage_line() {
    for arguments in [
        &["image", "remove"][..],
        &["image", "remove", "--key"][..],
        &["image", "remove", "--number", "3"][..],
        &[
            "image",
            "erase",
            "--key",
            "0123456789abcdef0123456789abcdef",
        ][..],
    ] {
        let output = backend(arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(log.contains("unknown `image` command"), "{log}");
        assert!(log.contains("|image remove --key <key>"), "{log}");
    }
}

#[test]
fn image_reconcile_refuses_any_argument_before_it_connects_to_anything() {
    for arguments in [
        &[
            "image",
            "reconcile",
            "--key",
            "0123456789abcdef0123456789abcdef",
        ][..],
        &["image", "reconcile", "--dry-run"][..],
        &["image", "reconcile", ""][..],
    ] {
        // A database it would reach, were the arguments read after connecting.
        let output = backend(arguments, &[DATABASE_URL]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(log.contains("unknown `image` command"), "{log}");
        assert!(log.contains("|image reconcile|"), "{log}");
        assert!(!log.contains("cannot connect"), "{log}");
    }
}

#[test]
fn member_remove_avatar_without_a_username_is_refused_with_the_usage_line() {
    for arguments in [
        &["member", "remove-avatar"][..],
        &["member", "remove-avatar", "--username"][..],
        &["member", "remove-avatar", "--email", "ana@correo.com"][..],
    ] {
        let output = backend(arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(log.contains("unknown `member` command"), "{log}");
        assert!(
            log.contains("|member remove-avatar --username <name>|"),
            "{log}"
        );
    }
}

#[test]
fn tag_commands_refuse_a_word_that_cannot_be_a_tag_before_they_connect_to_anything() {
    for (arguments, word) in [
        (&["tag", "refuse", "--tag", "#basura"][..], "#basura"),
        (&["tag", "allow", "--tag", "x"][..], "x"),
        (
            &["tag", "merge", "--from", "basura--s", "--into", "basura"][..],
            "basura--s",
        ),
        (
            &["tag", "merge", "--from", "basuras", "--into", "basura!"][..],
            "basura!",
        ),
    ] {
        let output = backend(arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(
            log.contains(&format!("`{word}` cannot be a Tag; write 2 to 30 letters")),
            "{log}"
        );
    }
}

#[test]
fn a_tag_command_it_does_not_know_is_refused_with_the_usage_line() {
    for arguments in [
        &["tag", "refuse"][..],
        &["tag", "refuse", "--tag"][..],
        &["tag", "merge", "--from", "basuras"][..],
        &["tag", "merge", "--into", "basura", "--from", "basuras"][..],
        &["tag", "delete", "--tag", "basura"][..],
    ] {
        let output = backend(arguments, &[]);

        assert!(!output.status.success(), "{arguments:?}");
        let log = log_of(&output);
        assert!(log.contains("unknown `tag` command"), "{log}");
        assert!(
            log.contains(
                "|tag refuse --tag <tag>|tag allow --tag <tag>|tag merge --from <tag> --into <tag>"
            ),
            "{log}"
        );
    }
}
