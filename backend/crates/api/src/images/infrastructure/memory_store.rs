use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use domain::images::application::{StoreError, StoredObject};
use time::{Duration, OffsetDateTime};

/// Pictures kept in memory, for the tests: they need nothing but Postgres. It can be told to
/// fail, as a bucket out of reach does, and logs each failure as the other adapters do.
///
/// Clones share what they hold, so a test keeps one and hands the other to `AppState`.
#[derive(Clone, Default)]
pub struct MemoryStore {
    objects: Arc<Mutex<BTreeMap<String, Object>>>,
    failing: Arc<AtomicBool>,
}

struct Object {
    bytes: Vec<u8>,
    written_at: OffsetDateTime,
}

impl MemoryStore {
    /// Makes every later call fail, and every clone's.
    pub fn fail(&self) {
        self.failing.store(true, Ordering::SeqCst);
    }

    /// Lets `elapsed` pass for every object held now, by moving when it was written that far
    /// into the past, as the tests' `let_time_pass` does for rows. Nothing sleeps.
    pub fn let_time_pass(&self, elapsed: Duration) {
        for object in self.objects().values_mut() {
            object.written_at -= elapsed;
        }
    }

    pub(super) fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), StoreError> {
        self.check("put", key)?;
        let object = Object {
            bytes,
            written_at: OffsetDateTime::now_utc(),
        };
        self.objects().insert(key.to_owned(), object);
        Ok(())
    }

    pub(super) fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.check("get", key)?;
        Ok(self.objects().get(key).map(|object| object.bytes.clone()))
    }

    pub(super) fn delete(&self, key: &str) -> Result<(), StoreError> {
        self.check("delete", key)?;
        self.objects().remove(key);
        Ok(())
    }

    pub(super) fn list(&self) -> Result<Vec<StoredObject>, StoreError> {
        self.check("list", "")?;
        Ok(self
            .objects()
            .iter()
            .map(|(key, object)| StoredObject {
                key: key.clone(),
                written_at: object.written_at,
            })
            .collect())
    }

    fn check(&self, operation: &'static str, key: &str) -> Result<(), StoreError> {
        if self.failing.load(Ordering::SeqCst) {
            tracing::error!(operation, key, "the image store in memory was told to fail");
            return Err(StoreError);
        }
        Ok(())
    }

    /// A test that panicked while holding the lock leaves the map as it was, which is still
    /// what was stored.
    fn objects(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Object>> {
        self.objects.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
