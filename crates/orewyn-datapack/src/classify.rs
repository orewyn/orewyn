//! What a file of the packs or of the vanilla data is, by its path.

use crate::changes::Kind;

/// What a file `data/<namespace>/<folder>/<name>.json` holds.
pub(crate) enum File {
    Tag { registry: String, id: String },
    Recipe { id: String },
    Changed { kind: Kind, id: String },
}

pub(crate) fn classify(path: &str) -> Option<File> {
    let rest = path.strip_prefix("data/")?.strip_suffix(".json")?;
    let (namespace, rest) = rest.split_once('/')?;
    if let Some(name) = rest.strip_prefix("recipe/") {
        let id = format!("{namespace}:{name}");
        return Some(File::Recipe { id });
    }
    if let Some((kind, name)) = Kind::of(rest) {
        let id = format!("{namespace}:{name}");
        return Some(File::Changed { kind, id });
    }
    let rest = rest.strip_prefix("tags/")?;
    // `worldgen/biome` is one registry of two folders.
    let folders = if rest.starts_with("worldgen/") { 2 } else { 1 };
    let at = rest.match_indices('/').nth(folders - 1)?.0;
    let (registry, name) = (rest.get(..at)?, rest.get(at + 1..)?);
    // The tags of functions name functions, which have their own reader.
    (registry != "function").then(|| File::Tag {
        registry: registry.to_owned(),
        id: format!("{namespace}:{name}"),
    })
}
