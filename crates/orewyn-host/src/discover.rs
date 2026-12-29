//! Finds the packages in the plugin directory.

use std::collections::BTreeMap;
use std::path::Path;

use crate::plugin::{Manifest, manifests_from_wasm};

use crate::plugin::host::error::BootError;
use crate::storage::file::read_within;

/// The most bytes of a package file: one with a baked world is large, but not this large.
const MAX_PACKAGE: u64 = 256 << 20;

/// A package file and the manifests in it.
#[derive(Clone)]
pub struct Package {
    /// The file name, for messages.
    pub file: String,
    /// The component bytes.
    pub bytes: Vec<u8>,
    /// The plugins it supplies.
    pub manifests: Vec<Manifest>,
}

/// Reads every `*.wasm` file of the directory, in file-name order. A
/// missing directory holds no plugins.
///
/// # Errors
///
/// An unreadable directory or file, a package without a valid manifest, or
/// a plugin ID that two packages supply.
pub fn discover(dir: &Path) -> Result<Vec<Package>, BootError> {
    let io = |e: std::io::Error| BootError::Dir {
        dir: dir.display().to_string(),
        reason: e.to_string(),
    };
    if !dir.exists() {
        tracing::info!(file.path = %dir.display(), "no plugin directory; no plugins start");
        return Ok(Vec::new());
    }
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .map_err(io)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "wasm"))
        .collect();
    files.sort();
    let mut out = Vec::new();
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for path in files {
        let file = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let bytes = read_within(&path, MAX_PACKAGE).map_err(|e| BootError::Dir {
            dir: path.display().to_string(),
            reason: e.to_string(),
        })?;
        let manifests = manifests_from_wasm(&bytes).map_err(|source| BootError::Manifest {
            file: file.clone(),
            source,
        })?;
        for m in &manifests {
            if let Some(first) = seen.insert(m.id.to_string(), file.clone()) {
                return Err(BootError::Duplicate {
                    plugin: m.id.to_string(),
                    first,
                    second: file,
                });
            }
        }
        out.push(Package {
            file,
            bytes,
            manifests,
        });
    }
    Ok(out)
}
