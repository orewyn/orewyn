//! The paths of the files of entries and tags, as in a data pack.

use crate::{REGISTRIES, valid_id};

/// A file of an entry or of a tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// One of [`REGISTRIES`].
    pub registry: &'static str,
    /// The full ID of the entry or of the tag.
    pub id: String,
    /// Whether it is a tag file.
    pub tag: bool,
}

/// What the file at `path` is, such as `data/acme/enchantment/zap.json` or
/// `data/minecraft/tags/worldgen/biome/is_forest.json`. `None` if it is no file of an entry
/// or a tag of one of [`REGISTRIES`].
#[must_use]
pub fn parse_path(path: &str) -> Option<File> {
    let rest = path.strip_prefix("data/")?.strip_suffix(".json")?;
    let (namespace, rest) = rest.split_once('/')?;
    let (rest, tag) = rest
        .strip_prefix("tags/")
        .map_or((rest, false), |rest| (rest, true));
    let (registry, name) = REGISTRIES.iter().find_map(|&registry| {
        let name = rest.strip_prefix(registry)?.strip_prefix('/')?;
        Some((registry, name))
    })?;
    let id = format!("{namespace}:{name}");
    valid_id(&id).then_some(File { registry, id, tag })
}
