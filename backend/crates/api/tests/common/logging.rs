//! What a test reads of the logs the code under test writes.

use std::io;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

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
}
