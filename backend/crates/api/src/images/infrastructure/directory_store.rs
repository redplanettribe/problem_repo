use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use domain::images::application::{StoreError, StoredObject};
use time::OffsetDateTime;

/// Pictures kept as files under one directory, for `just dev` and `just prod-local`, where a
/// Compose volume holds it: no bucket, no keys and no other service.
///
/// An object's key is its path below the directory. A key is read as nothing but that: one
/// that would name a place outside the directory, or the directory's own files, is refused.
#[derive(Clone)]
pub struct DirectoryStore {
    root: Arc<Path>,
}

/// Where a put writes its file before moving it under its key, so a read never finds half an
/// object. Its name starts with a dot, which no key's part may, so no key can name it.
const WRITING: &str = ".writing";

impl DirectoryStore {
    /// The store under `root`, which the first put creates.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root: root.into() }
    }

    pub(super) async fn put(&self, key: &str, bytes: Vec<u8>) -> Result<(), StoreError> {
        let root = Arc::clone(&self.root);
        self.at(key, move |path| write_object(&root, path, &bytes))
            .await
    }

    pub(super) async fn get(&self, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.at(key, |path| match fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        })
        .await
    }

    pub(super) async fn delete(&self, key: &str) -> Result<(), StoreError> {
        let root = Arc::clone(&self.root);
        self.at(key, move |path| delete_object(&root, path)).await
    }

    pub(super) async fn list(&self) -> Result<Vec<StoredObject>, StoreError> {
        let root = Arc::clone(&self.root);
        blocking(move || list_objects(&root))
            .await
            .map_err(|error| {
                tracing::error!(%error, "cannot list the image store's directory");
                StoreError
            })
    }

    /// Runs `work` on the path `key` names, off the async threads, once the key is known to
    /// stay inside the directory.
    async fn at<T: Send + 'static>(
        &self,
        key: &str,
        work: impl FnOnce(&Path) -> io::Result<T> + Send + 'static,
    ) -> Result<T, StoreError> {
        let Some(path) = self.path_of(key) else {
            tracing::warn!(
                key,
                "refused a key that would leave the image store's directory"
            );
            return Err(StoreError);
        };
        blocking(move || work(&path)).await.map_err(|error| {
            tracing::error!(key, %error, "the image store's directory failed");
            StoreError
        })
    }

    /// The path `key` names, or `None` when it would leave the directory: every part between
    /// slashes is a plain name, neither empty nor starting with a dot, so none is `..`, a root
    /// or the directory's own; and none holds a backslash or a NUL, which some systems read as
    /// a separator or an end.
    fn path_of(&self, key: &str) -> Option<PathBuf> {
        let plain =
            |part: &str| !part.is_empty() && !part.starts_with('.') && !part.contains(['\\', '\0']);
        key.split('/').all(plain).then(|| self.root.join(key))
    }
}

/// Puts `bytes` under `path` with a rename, which replaces the file in one step, so a read
/// finds the whole object or none of it.
fn write_object(root: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
    let writing = root.join(WRITING);
    fs::create_dir_all(&writing)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let partial = writing.join(unique_name());
    let written = write_file(&partial, bytes).and_then(|()| fs::rename(&partial, path));
    if written.is_err() {
        let _ = fs::remove_file(&partial);
    }
    written
}

fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    // The kernel stamps a write with a coarse clock that can lag the one `list`'s readers
    // compare with, so the time is set from the same clock they read.
    file.set_modified(SystemTime::now())
}

/// A name no other put of this process, or of another one, is writing under at the same time.
fn unique_name() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// Deletes the file at `path`, then every folder above it the deletion left empty, up to the
/// directory itself, so a deleted **Image** leaves no folder behind.
fn delete_object(root: &Path, path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        removed => removed?,
    }
    let folders = path
        .ancestors()
        .skip(1)
        .take_while(|folder| *folder != root);
    for folder in folders {
        if fs::remove_dir(folder).is_err() {
            break;
        }
    }
    Ok(())
}

/// Every file below `root` but its own, with when it was written; nothing when `root` is not
/// there yet.
fn list_objects(root: &Path) -> io::Result<Vec<StoredObject>> {
    let mut objects = Vec::new();
    let mut folders = vec![(root.to_path_buf(), String::new())];
    while let Some((folder, prefix)) = folders.pop() {
        let entries = match fs::read_dir(&folder) {
            Err(error) if error.kind() == io::ErrorKind::NotFound && prefix.is_empty() => {
                return Ok(objects);
            }
            entries => entries?,
        };
        for entry in entries {
            let entry = entry?;
            // A name that is not UTF-8, or starts with a dot, is no key's.
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let key = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let kind = entry.file_type()?;
            if kind.is_dir() {
                folders.push((entry.path(), key));
            } else if kind.is_file() {
                let written_at = OffsetDateTime::from(entry.metadata()?.modified()?);
                objects.push(StoredObject { key, written_at });
            }
        }
    }
    Ok(objects)
}

/// Runs `work` on a thread that may block, as every file system call does.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> io::Result<T> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(io::Error::other)?
}
