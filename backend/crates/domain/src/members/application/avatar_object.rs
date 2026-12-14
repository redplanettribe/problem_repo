use crate::images::application::ObjectStore;
use crate::members::AvatarKey;

/// Deletes the object of the **Avatar** keyed `key`, once nothing points at it: after a change,
/// a removal or a departure is stored. A store that fails fails nothing here: the adapter logged
/// why, and the hourly cleanup deletes what it left (ADR 0024).
pub(super) async fn delete_avatar_object<S: ObjectStore>(store: &S, key: &AvatarKey) {
    let _ = store.delete(&key.object()).await;
}
