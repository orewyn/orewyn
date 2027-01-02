//! What the cycle takes from the vanilla files, as the prepared data file keeps it: only
//! what follows from those files, before tags and packs
//! ([ADR-2971](../../../../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::biomes::{RawBiome, read_biomes};
use super::data::{read, wrong};
use super::error::SpawnDataError;
use super::light::Light;
use super::states::RawBlock;
use super::structures;
use super::types::RawType;
use super::variants::{RawVariants, read_variants};

#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub(super) struct Report {
    pub types: Vec<RawType>,
    pub kinds: Vec<RawBlock>,
    pub states: Vec<u16>,
}

/// `reports/spawn.json`, and what the cycle reads of the biomes, variants, dimension types
/// and structures.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub(crate) struct SpawnFiles {
    pub(super) report: Report,
    /// By biome ID, such as `minecraft:plains`.
    pub(super) biomes: BTreeMap<String, RawBiome>,
    pub(super) variants: RawVariants,
    pub(super) light: Light,
    /// How far the spawn lists of a structure reach past its pieces, by name.
    pub(super) reaches: BTreeMap<String, i32>,
}

impl SpawnFiles {
    /// Parses the files of `data/vanilla/<version>`, in `dir`.
    pub(crate) fn read(dir: &Path) -> Result<Self, SpawnDataError> {
        let path = dir.join("reports/spawn.json");
        let report = serde_json::from_value(read(&path)?);
        let report = report.map_err(|e| wrong(&path, e.to_string()))?;
        let minecraft = dir.join("data/minecraft");
        Ok(Self {
            report,
            biomes: read_biomes(&minecraft)?,
            variants: read_variants(&minecraft)?,
            light: Light::load(&minecraft)?,
            reaches: structures::reaches(&minecraft)?,
        })
    }
}
