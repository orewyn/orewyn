//! Finds the packages in the plugin directory.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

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
    /// The component bytes. Empty in a package that the instance keeps after its start:
    /// [`Package::loaded`] reads them again.
    pub bytes: Vec<u8>,
    /// The digest of the bytes.
    pub hash: u64,
    /// The plugins it supplies, which their copies share.
    pub manifests: Vec<Arc<Manifest>>,
}

impl Package {
    /// A package with these bytes.
    pub(crate) fn new(file: String, bytes: Vec<u8>, manifests: Vec<Manifest>) -> Self {
        Self {
            hash: crate::model::hash_bytes(&bytes),
            file,
            bytes,
            manifests: manifests.into_iter().map(Arc::new).collect(),
        }
    }

    /// The same package without its bytes, which is what stays in memory.
    pub(crate) fn kept(&self) -> Self {
        Self {
            file: self.file.clone(),
            bytes: Vec::new(),
            hash: self.hash,
            manifests: self.manifests.clone(),
        }
    }

    /// The package with its bytes, read from `dir` again if it does not hold them.
    pub(crate) fn loaded(&self, dir: &Path) -> Result<Self, String> {
        let mut package = self.clone();
        if package.bytes.is_empty() {
            let gone = |why: String| format!("{}: {why}", self.file);
            package.bytes = read_within(&dir.join(&self.file), MAX_PACKAGE)
                .map_err(|e| gone(format!("its package cannot be read again: {e}")))?;
            if crate::model::hash_bytes(&package.bytes) != self.hash {
                return Err(gone("its package changed during the reload".to_owned()));
            }
        }
        Ok(package)
    }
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
        out.push(Package::new(file, bytes, manifests));
    }
    Ok(out)
}
