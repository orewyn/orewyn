//! What the rules of blocks read of the biomes: their climate and whether fire
//! burns out fast in them.

use std::collections::BTreeMap;
use std::path::Path;

use super::data::json_files;
use crate::vanilla::worldgen::biome::BiomeTemperature;

/// The climate of a biome.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Climate {
    pub(crate) temperature: BiomeTemperature,
    pub(crate) has_precipitation: bool,
}

// ponytail: only the biomes of the vanilla data, the only ones that are in the registry.
// Upgrade path: read the biomes of data packs here once Orewyn loads them (#424).
pub(super) fn biome_climates(vanilla_dir: &Path) -> BTreeMap<String, Climate> {
    json_files(&vanilla_dir.join("data/minecraft/worldgen/biome"))
        .filter_map(|(id, doc)| {
            let climate = Climate {
                temperature: BiomeTemperature::from_json(&doc).ok()?,
                has_precipitation: doc["has_precipitation"] == true,
            };
            Some((id, climate))
        })
        .collect()
}

#[cfg(feature = "instance")]
pub(super) fn humid_biomes(vanilla_dir: &Path) -> std::collections::BTreeSet<String> {
    json_files(&vanilla_dir.join("data/minecraft/worldgen/biome"))
        .filter(|(_, doc)| doc["attributes"]["minecraft:gameplay/increased_fire_burnout"] == true)
        .map(|(id, _)| id)
        .collect()
}
