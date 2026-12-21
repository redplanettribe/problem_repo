//! What a test reads of the logs the code under test writes, through the subscriber the `backend`
//! binary installs, writing to a buffer.
//!
//! Each `*_logging.rs` is a binary of its own with one test: the subscriber is the test thread's
//! default, and tracing caches per call site whether anything listens, so tests running beside it
//! on other threads without one could hide its lines. The tests of `tests/logging.rs` share a
//! binary, since every one that sends a request captures its logs.

use std::io;
use std::sync::{Arc, Mutex};

use api::{LogFormat, subscriber};
use serde_json::{Map, Value};
use tracing::subscriber::DefaultGuard;

/// Captures what this thread logs at `level` or above, as the JSON lines production writes, until
/// the guard is dropped.
pub fn capture_logs(level: &str) -> (DefaultGuard, Buffer) {
    capture_logs_as(LogFormat::Json, level)
}

/// As `capture_logs`, in `format` and at `directives`, which `RUST_LOG` takes.
pub fn capture_logs_as(format: LogFormat, directives: &str) -> (DefaultGuard, Buffer) {
    let buffer = Buffer::default();
    let writer = buffer.clone();
    let guard =
        tracing::subscriber::set_default(subscriber(format, directives, move || writer.clone()));
    (guard, buffer)
}

/// Every byte a log subscriber writes, shared with the test that reads it.
#[derive(Clone, Default)]
pub struct Buffer(Arc<Mutex<Vec<u8>>>);

impl io::Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Buffer {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }

    /// Each line parsed as one JSON object.
    pub fn lines(&self) -> Vec<Map<String, Value>> {
        self.text()
            .lines()
            .map(|line| match serde_json::from_str(line) {
                Ok(Value::Object(object)) => object,
                _ => panic!("not a JSON object: {line}"),
            })
            .collect()
    }

    /// The lines whose message is `message`, in the order they were logged.
    pub fn lines_saying(&self, message: &str) -> Vec<Map<String, Value>> {
        self.lines()
            .into_iter()
            .filter(|line| line["message"] == message)
            .collect()
    }

    /// The first line whose message is `message`, which must be there.
    pub fn first_line_saying(&self, message: &str) -> Map<String, Value> {
        self.lines_saying(message)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{message:?} is not logged: {}", self.text()))
    }
}
