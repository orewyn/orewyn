//! Reading a biome parameter report (`reports/biome_parameters/overworld.json`) into a
//! [`BiomeSource`], once for the process.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Deserialize;
use serde::de::{Deserializer, Error as _};
use serde_json::Value;

use super::parameters::ParameterPoint;
use super::tree::BiomeSource;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::shared::Shared;

/// The sources that generators hold, by the report they were read from.
static SOURCES: Shared<PathBuf, BiomeSource> = Shared::new();

#[derive(Deserialize)]
struct Report {
    biomes: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    biome: String,
    #[serde(deserialize_with = "point")]
    parameters: ParameterPoint,
}

/// One entry's parameters, turned into a point before the next entry is read.
fn point<'de, D: Deserializer<'de>>(from: D) -> Result<ParameterPoint, D::Error> {
    let json = Value::deserialize(from)?;
    ParameterPoint::from_json(&json).map_err(D::Error::custom)
}

impl BiomeSource {
    /// Reads a biome parameter report that is already a JSON value.
    ///
    /// # Errors
    /// When the report is malformed.
    pub fn from_report(json: &Value) -> Result<Self, DataError> {
        let report = Report::deserialize(json)
            .map_err(|e| DataError::invalid(format!("biome report: {e}")))?;
        Self::of(report)
    }

    /// The source of the report at `path`, shared with every generator that reads the same
    /// file. The 3.5 MB report is read entry by entry: as a JSON value it took 20 MB, once
    /// for each worker.
    ///
    /// # Errors
    /// When the report is missing or malformed.
    pub fn shared(path: &Path) -> Result<Arc<Self>, DataError> {
        SOURCES.get(&path.to_path_buf(), || {
            let text = std::fs::read_to_string(path).map_err(|source| DataError::Read {
                path: path.to_path_buf(),
                source,
            })?;
            let report: Report =
                serde_json::from_str(&text).map_err(|source| DataError::Parse {
                    path: path.to_path_buf(),
                    source,
                })?;
            Self::of(report)
        })
    }

    fn of(report: Report) -> Result<Self, DataError> {
        let entries: Vec<(String, ParameterPoint)> = report
            .biomes
            .into_iter()
            .map(|e| (e.biome, e.parameters))
            .collect();
        Self::new(&entries)
    }

    /// The biome of every entry, in the order of the report.
    #[must_use]
    pub fn biomes(&self) -> &[Arc<str>] {
        &self.biomes
    }
}
