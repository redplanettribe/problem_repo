use time::OffsetDateTime;

/// The store failed. The adapter has already logged why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the store failed")]
pub struct StoreError;

/// An object the store holds, as its list names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredObject {
    /// The key it was put under.
    pub key: String,
    /// When it was written, which the hourly cleanup measures an object's age by, so that an
    /// upload between its objects and its row is never taken for one nothing points at.
    pub written_at: OffsetDateTime,
}

/// Where the bytes of every picture are kept, under a key (ADR 0024): a bucket in production, a
/// directory locally and memory in the tests.
///
/// A missing object is an outcome, never a failure: the row is the truth and the store may lag
/// it either way, an object written before its row or left behind after it.
#[expect(
    async_fn_in_trait,
    reason = "use cases are generic over the port, so the future's Send bound is resolved at each call site"
)]
pub trait ObjectStore {
    /// Stores `bytes` under `key`, replacing whatever the key held.
    async fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), StoreError>;

    /// The bytes stored under `key`, or `None` when it holds nothing.
    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError>;

    /// Deletes what `key` holds; a key that holds nothing is already as asked.
    async fn delete(&self, key: &str) -> Result<(), StoreError>;

    /// Every object the store holds, in no particular order.
    async fn list(&self) -> Result<Vec<StoredObject>, StoreError>;
}
