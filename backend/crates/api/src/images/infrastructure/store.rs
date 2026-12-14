use domain::images::application::{ObjectStore, StoreError, StoredObject};

use super::directory_store::DirectoryStore;
use super::memory_store::MemoryStore;
use crate::platform::config::ImageStoreConfig;

/// Where pictures are kept: the adapter of the `domain` crate's `ObjectStore` port (ADR 0024).
///
/// An enum that implements the port by matching on itself, as the sender of **Login codes**
/// does, so `AppState` names one type and nothing is `dyn`.
#[derive(Clone)]
pub enum StoreAdapter {
    /// Files under a directory, for `just dev` and `just prod-local`.
    Directory(DirectoryStore),
    /// Memory, for the tests. No configuration selects it.
    Memory(MemoryStore),
}

impl StoreAdapter {
    /// The store `IMAGE_STORE` asks for.
    #[must_use]
    pub fn from_config(config: &ImageStoreConfig) -> Self {
        match config {
            ImageStoreConfig::Directory(root) => Self::Directory(DirectoryStore::new(root.clone())),
        }
    }
}

impl ObjectStore for StoreAdapter {
    async fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), StoreError> {
        match self {
            Self::Directory(directory) => directory.put(key, bytes).await,
            Self::Memory(memory) => {
                memory.put(key, bytes);
                Ok(())
            }
        }
    }

    async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        match self {
            Self::Directory(directory) => directory.get(key).await,
            Self::Memory(memory) => Ok(memory.get(key)),
        }
    }

    async fn delete(&self, key: &str) -> Result<(), StoreError> {
        match self {
            Self::Directory(directory) => directory.delete(key).await,
            Self::Memory(memory) => {
                memory.delete(key);
                Ok(())
            }
        }
    }

    async fn list(&self) -> Result<Vec<StoredObject>, StoreError> {
        match self {
            Self::Directory(directory) => directory.list().await,
            Self::Memory(memory) => Ok(memory.list()),
        }
    }
}
