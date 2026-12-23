//! Offline-mode player IDs.

use md5::{Digest, Md5};
use uuid::{Builder, Uuid};

/// The ID vanilla gives a player in offline mode: a version 3 UUID of the
/// MD5 of `OfflinePlayer:<name>`.
#[must_use]
pub fn offline_uuid(name: &str) -> Uuid {
    let hash = Md5::digest(format!("OfflinePlayer:{name}").as_bytes());
    Builder::from_md5_bytes(hash.into()).into_uuid()
}
