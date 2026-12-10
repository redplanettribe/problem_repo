//! Tests of the `backend` binary itself: what `serve` refuses to start with.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::process::{Command, Output};

/// Runs `backend serve` with only the variables in `env`. The configuration is read before the
/// database is reached or the port bound, so a refused start needs neither.
fn serve(env: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_backend"))
        .arg("serve")
        .env_clear()
        .envs(env.iter().copied())
        .output()
        .unwrap()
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
const SES_VARIABLES: [(&str, &str); 5] = [
    ("AWS_REGION", "us-east-1"),
    ("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE"),
    ("AWS_SECRET_ACCESS_KEY", "not-a-real-secret"),
    ("LOGIN_EMAIL_FROM", "codigo@login.example.test"),
    ("SES_CONFIGURATION_SET", "login"),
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

    let output = serve(&env);

    assert!(!output.status.success());
    let log = log_of(&output);
    assert!(
        log.contains("AWS_REGION is not the name of an AWS region"),
        "{log}"
    );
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
    let output = serve(&[DATABASE_URL, PUBLIC_ORIGIN, ("LOGIN_CODE_SENDER", "log")]);

    assert_only_the_database_stopped_it(&output);
}

#[test]
fn the_ses_sender_starts_with_every_one_of_its_variables() {
    let mut env = vec![DATABASE_URL, PUBLIC_ORIGIN, ("LOGIN_CODE_SENDER", "ses")];
    env.extend(SES_VARIABLES);

    let output = serve(&env);

    assert_only_the_database_stopped_it(&output);
    let log = log_of(&output);
    assert!(!log.contains("not-a-real-secret"), "{log}");
}
