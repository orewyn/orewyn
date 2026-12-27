//! The names of the files of an ID.

use std::path::{Path, PathBuf};

use crate::model::plain_id_part;

/// The name of the file of `id` in a pack. `None` for an ID that could leave its folder.
pub(super) fn entry(id: &str, kind: &str, extension: &str) -> Option<String> {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let plain = plain_id_part(namespace) && path.split('/').all(plain_id_part);
    plain.then(|| format!("data/{namespace}/{kind}/{path}.{extension}"))
}

/// The file of `id` under `root`, laid out as in a pack without its `data` folder.
pub(super) fn file(root: &Path, id: &str, kind: &str, extension: &str) -> Option<PathBuf> {
    let entry = entry(id, kind, extension)?;
    Some(root.join(entry.strip_prefix("data/")?))
}
