//! The `orewyn:data` custom section of a package: the registry entries and tags that its
//! plugins add, as the files of a data pack
//! ([ADR-2615](../../../docs/adr/ADR-2615-plugins-add-registry-entries-as-data.md)). The
//! section is one JSON object that maps each path, such as
//! `data/acme/enchantment/zap.json`, to what the file says. A native plugin passes the same
//! files.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::plugin::error::ManifestError;
use crate::plugin::manifest::Manifest;
use crate::plugin::section::with_section;

/// The name of the custom section.
pub const DATA_SECTION: &str = "orewyn:data";
/// The longest section, in bytes.
pub const MAX_DATA: usize = 1 << 20;
/// The most files of one section.
pub const MAX_DATA_FILES: usize = 1024;

/// The files of a data folder by path.
pub type DataFiles = BTreeMap<String, Value>;

fn too_large(what: &str, limit: usize) -> ManifestError {
    ManifestError::Data(format!("it has more than {limit} {what}"))
}

/// Reads the files of a section.
///
/// # Errors
///
/// Fails if the section is too long, has too many files or is no JSON object.
pub fn files_from_section(data: &[u8]) -> Result<DataFiles, ManifestError> {
    if data.len() > MAX_DATA {
        return Err(too_large("bytes", MAX_DATA));
    }
    let files: DataFiles =
        serde_json::from_slice(data).map_err(|e| ManifestError::Data(e.to_string()))?;
    if files.len() > MAX_DATA_FILES {
        return Err(too_large("files", MAX_DATA_FILES));
    }
    Ok(files)
}

/// Adds the `orewyn:data` section with `files` to a WebAssembly file. Without files, it
/// gives the file as it is.
///
/// # Errors
///
/// Fails if the files are over a limit of the section.
pub fn wasm_with_data(wasm: &[u8], files: &DataFiles) -> Result<Vec<u8>, ManifestError> {
    if files.is_empty() {
        return Ok(wasm.to_vec());
    }
    let data = serde_json::to_vec(files).map_err(|e| ManifestError::Data(e.to_string()))?;
    files_from_section(&data)?;
    Ok(with_section(wasm, DATA_SECTION, &data))
}

fn namespace_of(id: &str) -> &str {
    id.split_once(':').map_or(id, |(namespace, _)| namespace)
}

/// Gives each file of a package to one of its plugins: one of the file's namespace, if there
/// is one, and one that asks for the permission before one that does not. An entry of
/// another namespace goes to a plugin too, which then does not load.
pub fn add_data(all: &mut [Manifest], files: DataFiles) {
    for (path, json) in files {
        let namespace = path.split('/').nth(1).unwrap_or_default();
        let is_tag = path.split('/').nth(2) == Some("tags");
        let rank = |m: &Manifest| {
            let own = !is_tag && namespace_of(m.id.as_str()) == namespace;
            let asks = m.permissions.request.contains(REGISTRY_WRITE);
            (!own, !asks)
        };
        if let Some(owner) = all.iter_mut().min_by_key(|m| rank(m)) {
            owner.data.insert(path, json);
        }
    }
}

/// The permission of a plugin that adds registry entries.
pub const REGISTRY_WRITE: &str = "host:registry/write";
