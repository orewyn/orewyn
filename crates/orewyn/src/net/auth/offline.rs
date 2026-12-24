//! Offline-mode player IDs.

use md5::{Digest, Md5};
use uuid::{Builder, Uuid};

/// The version 3 UUID that Java's `UUID.nameUUIDFromBytes` gives a name.
#[must_use]
pub fn name_uuid(name: &str) -> Uuid {
    Builder::from_md5_bytes(Md5::digest(name.as_bytes()).into()).into_uuid()
}

/// The ID vanilla gives a player in offline mode: a version 3 UUID of the
/// MD5 of `OfflinePlayer:<name>`.
#[must_use]
pub fn offline_uuid(name: &str) -> Uuid {
    name_uuid(&format!("OfflinePlayer:{name}"))
}
