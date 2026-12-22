//! The worldgen data of `data/vanilla/<version>/`: noise parameters, density functions
//! and noise settings, read as JSON.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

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

fn read_json(path: PathBuf) -> Result<Value, DataError> {
    let text = std::fs::read_to_string(&path).map_err(|source| DataError::Read {
        path: path.clone(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| DataError::Parse { path, source })
}

/// The `data/minecraft/worldgen` folder of one vanilla version.
#[derive(Clone, Debug)]
pub struct WorldgenData {
    root: PathBuf,
    /// The files read so far, shared by the clones: the material rules are read for every
    /// chunk.
    read: Arc<Mutex<BTreeMap<PathBuf, Arc<Value>>>>,
}

impl WorldgenData {
    /// The data under `vanilla_dir`, which is `data/vanilla/<version>`.
    #[must_use]
    pub fn new(vanilla_dir: &Path) -> Self {
        Self {
            root: vanilla_dir.join("data/minecraft/worldgen"),
            read: Arc::default(),
        }
    }

    /// The JSON of `registry/<name>.json`; `id` may start with `minecraft:`.
    ///
    /// # Errors
    /// When the file is missing or is not JSON.
    pub fn read(&self, registry: &str, id: &str) -> Result<Value, DataError> {
        self.json(&self.root.join(registry), id)
    }

    /// The structure template `id`, which sits beside the `worldgen` directory.
    ///
    /// # Errors
    /// When the file is missing or is not JSON.
    pub fn structure(&self, id: &str) -> Result<Value, DataError> {
        self.json(&self.root.with_file_name("structure"), id)
    }

    fn json(&self, dir: &Path, id: &str) -> Result<Value, DataError> {
        let name = id.strip_prefix("minecraft:").unwrap_or(id);
        let path = dir.join(format!("{name}.json"));
        let cache = || self.read.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(json) = cache().get(&path) {
            return Ok(Value::clone(json));
        }
        let json = read_json(path.clone())?;
        cache().insert(path, Arc::new(json.clone()));
        Ok(json)
    }
}

impl WorldgenData {
    /// The `data/vanilla/<version>/reports/biome_parameters/<preset>.json` report that sits
    /// beside the worldgen data.
    pub(crate) fn biome_parameters(vanilla_dir: &Path, preset: &str) -> Result<Value, DataError> {
        let path = vanilla_dir.join(format!("reports/biome_parameters/{preset}.json"));
        read_json(path)
    }
}

/// The IDs of a holder set of the data: one ID, or a list of them.
pub(crate) fn ids(value: &Value) -> Vec<String> {
    match value {
        Value::Array(list) => list
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        other => other.as_str().map(str::to_owned).into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::ids;

    #[test]
    fn a_holder_set_is_one_id_or_a_list() {
        assert_eq!(ids(&serde_json::json!("a:b")), ["a:b"]);
        assert_eq!(ids(&serde_json::json!(["a:b", "c:d"])), ["a:b", "c:d"]);
        assert!(ids(&serde_json::Value::Null).is_empty());
    }
}
