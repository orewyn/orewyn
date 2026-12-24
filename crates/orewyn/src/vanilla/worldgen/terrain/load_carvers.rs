//! The carvers of every biome, read once for a generator.

use std::collections::BTreeMap;

use crate::vanilla::worldgen::carver::Carver;
use crate::vanilla::worldgen::data::{DataError, WorldgenData, ids};

pub(super) type Carvers = (BTreeMap<String, Carver>, BTreeMap<String, Vec<String>>);

/// The carvers of every biome that the source can give, read once.
pub(super) fn load_carvers(data: &WorldgenData, biomes: &[String]) -> Result<Carvers, DataError> {
    let mut carvers = BTreeMap::new();
    let mut by_biome = BTreeMap::new();
    for biome in biomes {
        let names = ids(&data.read("biome", biome)?["carvers"]);
        for id in &names {
            if !carvers.contains_key(id) {
                carvers.insert(id.clone(), Carver::load(data, id)?);
            }
        }
        by_biome.insert(biome.clone(), names);
    }
    Ok((carvers, by_biome))
}
