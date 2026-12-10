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
