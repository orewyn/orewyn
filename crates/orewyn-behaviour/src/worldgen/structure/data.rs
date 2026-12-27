//! Structure sets, structures and biome tags, read once from the extracted data.

use std::path::Path;

use serde_json::Value;

use crate::vanilla::worldgen::data::DataError;

/// Reads and parses a JSON file.
pub(super) fn read_json(file: &Path) -> Result<Value, DataError> {
    let text = std::fs::read_to_string(file).map_err(|source| DataError::Read {
        path: file.to_owned(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| DataError::Parse {
        path: file.to_owned(),
        source,
    })
}
