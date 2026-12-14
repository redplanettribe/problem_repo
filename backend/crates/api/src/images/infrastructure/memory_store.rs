use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use domain::images::application::StoredObject;
use time::OffsetDateTime;

/// Pictures kept in memory, for the tests: they need nothing but Postgres.
///
/// Clones share what they hold, so a test keeps one and hands the other to `AppState`.
#[derive(Clone, Default)]
pub struct MemoryStore {
    objects: Arc<Mutex<BTreeMap<String, Object>>>,
}

struct Object {
    bytes: Vec<u8>,
    written_at: OffsetDateTime,
}

impl MemoryStore {
    pub(super) fn put(&self, key: &str, bytes: Vec<u8>) {
        let object = Object {
            bytes,
            written_at: OffsetDateTime::now_utc(),
        };
        self.objects().insert(key.to_owned(), object);
    }

    pub(super) fn get(&self, key: &str) -> Option<Vec<u8>> {
        self.objects().get(key).map(|object| object.bytes.clone())
    }

    pub(super) fn delete(&self, key: &str) {
        self.objects().remove(key);
    }

    pub(super) fn list(&self) -> Vec<StoredObject> {
        self.objects()
            .iter()
            .map(|(key, object)| StoredObject {
                key: key.clone(),
                written_at: object.written_at,
            })
            .collect()
    }

    /// A test that panicked while holding the lock leaves the map as it was, which is still
    /// what was stored.
    fn objects(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Object>> {
        self.objects.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
