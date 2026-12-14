//! The store pictures are kept in (ADR 0024): one set of tests run against the memory store the
//! router tests use and the directory store of the local stack, so that what the one promises
//! the other keeps; and what only the directory must refuse, a key that would leave it.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use api::{DirectoryStore, MemoryStore, StoreAdapter};
use domain::images::application::{ObjectStore, StoreError};
use time::OffsetDateTime;

/// A directory of its own under the system's temporary one, removed with everything in it when
/// the test ends.
struct ScratchDirectory(PathBuf);

impl ScratchDirectory {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "image-store-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A store as one test uses it, with the directory it may write in kept for as long as it.
struct Fixture {
    store: StoreAdapter,
    _scratch: Option<ScratchDirectory>,
}

fn memory() -> Fixture {
    Fixture {
        store: StoreAdapter::Memory(MemoryStore::default()),
        _scratch: None,
    }
}

fn directory() -> Fixture {
    let scratch = ScratchDirectory::new();
    Fixture {
        store: StoreAdapter::Directory(DirectoryStore::new(scratch.path().join("store"))),
        _scratch: Some(scratch),
    }
}

const KEY: &str = "images/0123456789abcdef0123456789abcdef/1600.jpg";
const BYTES: &[u8] = b"\xff\xd8\xff\xe0 not really a JPEG";

/// What every store promises, written once and run against each.
mod contract {
    use super::*;

    pub async fn an_object_put_is_got_back_with_the_same_bytes(store: &StoreAdapter) {
        store.put(KEY, BYTES.to_vec()).await.unwrap();

        assert_eq!(store.get(KEY).await, Ok(Some(BYTES.to_vec())));
    }

    pub async fn a_key_that_holds_nothing_is_got_as_missing(store: &StoreAdapter) {
        assert_eq!(store.get(KEY).await, Ok(None));
    }

    pub async fn an_object_deleted_is_got_as_missing(store: &StoreAdapter) {
        store.put(KEY, BYTES.to_vec()).await.unwrap();

        store.delete(KEY).await.unwrap();

        assert_eq!(store.get(KEY).await, Ok(None));
    }

    pub async fn deleting_a_key_that_holds_nothing_is_not_an_error(store: &StoreAdapter) {
        assert_eq!(store.delete(KEY).await, Ok(()));
    }

    pub async fn putting_under_a_key_again_replaces_its_bytes(store: &StoreAdapter) {
        store.put(KEY, b"first".to_vec()).await.unwrap();

        store.put(KEY, b"second".to_vec()).await.unwrap();

        assert_eq!(store.get(KEY).await, Ok(Some(b"second".to_vec())));
    }

    pub async fn the_list_holds_what_was_put_and_when(store: &StoreAdapter) {
        let avatar = "avatars/fedcba9876543210fedcba9876543210.jpg";
        let before = OffsetDateTime::now_utc();

        store.put(KEY, BYTES.to_vec()).await.unwrap();
        store.put(avatar, BYTES.to_vec()).await.unwrap();

        let after = OffsetDateTime::now_utc();
        let mut listed = store.list().await.unwrap();
        listed.sort_by(|one, other| one.key.cmp(&other.key));
        let keys: Vec<&str> = listed.iter().map(|object| object.key.as_str()).collect();
        assert_eq!(keys, [avatar, KEY]);
        for object in &listed {
            assert!(
                before <= object.written_at && object.written_at <= after,
                "{object:?} was not written between {before} and {after}"
            );
        }
    }

    pub async fn a_deleted_object_leaves_the_list(store: &StoreAdapter) {
        store.put(KEY, BYTES.to_vec()).await.unwrap();

        store.delete(KEY).await.unwrap();

        assert_eq!(store.list().await, Ok(vec![]));
    }

    pub async fn an_empty_store_lists_nothing(store: &StoreAdapter) {
        assert_eq!(store.list().await, Ok(vec![]));
    }
}

/// Runs every test of [`contract`] against the store `$fixture` builds.
macro_rules! run_the_contract_against {
    ($adapter:ident, $fixture:path) => {
        mod $adapter {
            use super::contract;

            run_the_contract_against!(@tests $fixture;
                an_object_put_is_got_back_with_the_same_bytes,
                a_key_that_holds_nothing_is_got_as_missing,
                an_object_deleted_is_got_as_missing,
                deleting_a_key_that_holds_nothing_is_not_an_error,
                putting_under_a_key_again_replaces_its_bytes,
                the_list_holds_what_was_put_and_when,
                a_deleted_object_leaves_the_list,
                an_empty_store_lists_nothing,
            );
        }
    };
    (@tests $fixture:path; $($test:ident),* $(,)?) => {
        $(
            #[tokio::test]
            async fn $test() {
                let fixture = $fixture();
                contract::$test(&fixture.store).await;
            }
        )*
    };
}

run_the_contract_against!(the_memory_store, super::memory);
run_the_contract_against!(the_directory_store, super::directory);

#[tokio::test]
async fn the_directory_store_keeps_its_objects_for_the_next_process() {
    let scratch = ScratchDirectory::new();
    let root = scratch.path().join("store");
    StoreAdapter::Directory(DirectoryStore::new(root.clone()))
        .put(KEY, BYTES.to_vec())
        .await
        .unwrap();

    let restarted = StoreAdapter::Directory(DirectoryStore::new(root));

    assert_eq!(restarted.get(KEY).await, Ok(Some(BYTES.to_vec())));
}

/// Keys that name a place outside the store's directory, or a file of its own beside the
/// objects, each written as a key on its way out would be.
fn keys_that_leave(scratch: &Path) -> Vec<String> {
    vec![
        "../outside.jpg".to_owned(),
        "images/../../outside.jpg".to_owned(),
        "images/./../../outside.jpg".to_owned(),
        scratch.join("outside.jpg").to_str().unwrap().to_owned(),
        "images//outside.jpg".to_owned(),
        "images\\..\\..\\outside.jpg".to_owned(),
        ".writing/outside.jpg".to_owned(),
        String::new(),
    ]
}

#[tokio::test]
async fn the_directory_store_refuses_to_put_under_a_key_that_leaves_its_directory() {
    let scratch = ScratchDirectory::new();
    let store = StoreAdapter::Directory(DirectoryStore::new(scratch.path().join("store")));

    for key in keys_that_leave(scratch.path()) {
        assert_eq!(
            store.put(&key, BYTES.to_vec()).await,
            Err(StoreError),
            "{key:?}"
        );
    }

    assert!(!scratch.path().join("outside.jpg").exists());
    assert_eq!(store.list().await, Ok(vec![]));
}

#[tokio::test]
async fn the_directory_store_refuses_to_get_or_delete_under_a_key_that_leaves_its_directory() {
    let scratch = ScratchDirectory::new();
    let store = StoreAdapter::Directory(DirectoryStore::new(scratch.path().join("store")));
    let outside = scratch.path().join("outside.jpg");
    std::fs::write(&outside, BYTES).unwrap();

    for key in keys_that_leave(scratch.path()) {
        assert_eq!(store.get(&key).await, Err(StoreError), "{key:?}");
        assert_eq!(store.delete(&key).await, Err(StoreError), "{key:?}");
    }

    assert_eq!(std::fs::read(&outside).unwrap(), BYTES);
}
