//! The worldgen data of `data/vanilla/<version>/`: noise parameters, density functions
//! and noise settings, read as JSON.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Why worldgen data could not be read or understood.
#[derive(Debug, thiserror::Error)]
pub enum DataError {
    /// A file could not be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// A file is not JSON.
    #[error("{path} is not valid JSON: {source}")]
    Parse {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: serde_json::Error,
    },
    /// A value has the wrong shape.
    #[error("{what}")]
    Invalid {
        /// What is wrong, with where.
        what: String,
    },
}

impl DataError {
    /// A shape error.
    pub fn invalid(what: impl Into<String>) -> Self {
        Self::Invalid { what: what.into() }
    }
}

/// The `data/minecraft/worldgen` folder of one vanilla version.
#[derive(Clone, Debug)]
pub struct WorldgenData {
    root: PathBuf,
}

impl WorldgenData {
    /// The data under `vanilla_dir`, which is `data/vanilla/<version>`.
    #[must_use]
    pub fn new(vanilla_dir: &Path) -> Self {
        Self {
            root: vanilla_dir.join("data/minecraft/worldgen"),
        }
    }

    /// The JSON of `registry/<name>.json`; `id` may start with `minecraft:`.
    ///
    /// # Errors
    /// When the file is missing or is not JSON.
    pub fn read(&self, registry: &str, id: &str) -> Result<Value, DataError> {
        let name = id.strip_prefix("minecraft:").unwrap_or(id);
        let path = self.root.join(registry).join(format!("{name}.json"));
        let text = std::fs::read_to_string(&path).map_err(|source| DataError::Read {
            path: path.clone(),
            source,
        })?;
        serde_json::from_str(&text).map_err(|source| DataError::Parse { path, source })
    }
}
