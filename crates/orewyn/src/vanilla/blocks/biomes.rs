//! What the rules of blocks read of the biomes: their climate and whether fire
//! burns out fast in them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::data::json_files;
use crate::vanilla::worldgen::biome::BiomeTemperature;

/// The climate of a biome.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub(crate) struct Climate {
    pub(crate) temperature: BiomeTemperature,
    pub(crate) has_precipitation: bool,
}

/// What the biome files say to the rules of blocks, by biome name.
#[derive(Debug, Default, PartialEq, Deserialize, Serialize)]
pub(crate) struct BlockBiomes {
    pub(crate) climates: BTreeMap<String, Climate>,
    /// The biomes in which fire burns out faster.
    pub(crate) humid: BTreeSet<String>,
}

// ponytail: only the biomes of the vanilla data, the only ones that are in the registry.
// Upgrade path: read the biomes of data packs here once Orewyn loads them (#424).
pub(crate) fn read_biomes(vanilla_dir: &Path) -> BlockBiomes {
    let mut out = BlockBiomes::default();
    for (id, doc) in json_files(&vanilla_dir.join("data/minecraft/worldgen/biome")) {
        if doc["attributes"]["minecraft:gameplay/increased_fire_burnout"] == true {
            out.humid.insert(id.clone());
        }
        if let Ok(temperature) = BiomeTemperature::from_json(&doc) {
            let climate = Climate {
                temperature,
                has_precipitation: doc["has_precipitation"] == true,
            };
            out.climates.insert(id, climate);
        }
    }
    out
}
