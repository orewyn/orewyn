//! The tags and the spawn costs of the biomes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::data::{Biome, Kind, read, strip, wrong};
use super::error::SpawnDataError;
use crate::vanilla::worldgen::math::java::d2f;

/// The members of a tag that `known` names, each `namespace:name`.
pub(super) fn tag(
    tags: &orewyn_datapack::Tags,
    registry: &str,
    name: &str,
    known: &[String],
) -> Result<BTreeSet<String>, SpawnDataError> {
    let members = tags.members(registry, name);
    let members = members.ok_or_else(|| {
        wrong(
            Path::new(registry),
            format!("there is no tag `{name}`: run `orewyn extract-data`"),
        )
    })?;
    Ok(members
        .iter()
        .filter(|m| known.iter().any(|k| **k == ***m))
        .map(ToString::to_string)
        .collect())
}

/// Every tag of a registry by its name, such as `has_structure/igloo`.
pub(super) fn every_tag(
    tags: &orewyn_datapack::Tags,
    registry: &str,
    known: &[String],
) -> Result<BTreeMap<String, BTreeSet<String>>, SpawnDataError> {
    tags.of(registry)
        .map(|(name, _)| {
            let members = tag(tags, registry, name, known)?;
            let name = name.strip_prefix("minecraft:").unwrap_or(name);
            Ok((name.to_owned(), members))
        })
        .collect()
}

/// What one biome file says of spawns.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub(super) struct RawBiome {
    /// The energy budget and charge of the types that have a cost, by name.
    costs: Vec<(String, f64, f64)>,
    animals: f32,
}

fn biome_path(minecraft: &Path, name: &str) -> PathBuf {
    minecraft
        .join("worldgen/biome")
        .join(format!("{}.json", name.trim_start_matches("minecraft:")))
}

/// Every biome of the vanilla data, by its ID.
pub(super) fn read_biomes(minecraft: &Path) -> Result<BTreeMap<String, RawBiome>, SpawnDataError> {
    let folder = minecraft.join("worldgen/biome");
    let read_error = |source| SpawnDataError::Read {
        path: folder.clone(),
        source,
    };
    let mut out = BTreeMap::new();
    for file in std::fs::read_dir(&folder).map_err(read_error)? {
        let path = file.map_err(read_error)?.path();
        if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
            out.insert(format!("minecraft:{name}"), read_biome(&path)?);
        }
    }
    Ok(out)
}

fn read_biome(path: &Path) -> Result<RawBiome, SpawnDataError> {
    let json = read(path)?;
    let spawns = &json["attributes"]["minecraft:gameplay/natural_mob_spawns"]["argument"];
    let chance = &json["attributes"]["minecraft:gameplay/creature_world_gen_spawn_probability"];
    let costs = spawns["spawn_costs"].as_object().into_iter().flatten();
    let costs = costs
        .map(|(name, cost)| {
            let budget = cost["energy_budget"].as_f64();
            let (Some(budget), Some(charge)) = (budget, cost["charge"].as_f64()) else {
                return Err(wrong(
                    path,
                    format!("the cost of `{name}` is not two numbers"),
                ));
            };
            Ok((name.clone(), budget, charge))
        })
        .collect::<Result<_, _>>()?;
    Ok(RawBiome {
        costs,
        // No value for the chance of animals in a new chunk.
        animals: chance.as_f64().map_or(0.1, d2f),
    })
}

/// The spawn costs of a biome, and its chance of animals in a new chunk.
pub(super) fn biome(
    minecraft: &Path,
    name: &str,
    raw: Option<&RawBiome>,
    kinds: &[Kind],
) -> Result<Biome, SpawnDataError> {
    // A biome of a datapack that is not in the vanilla data spawns nothing.
    let Some(raw) = raw else {
        return Ok(Biome::default());
    };
    let mut biome = Biome {
        animals: raw.animals,
        ..Biome::default()
    };
    for (kind, budget, charge) in &raw.costs {
        let at = index(&biome_path(minecraft, name), kind, kinds)?;
        biome.costs.insert(at, (*budget, *charge));
    }
    Ok(biome)
}

fn index(path: &Path, name: &str, kinds: &[Kind]) -> Result<usize, SpawnDataError> {
    let name = strip(name);
    kinds
        .iter()
        .position(|k| k.name == name)
        .ok_or_else(|| wrong(path, format!("unknown mob type `{name}`")))
}

/// A number, or a uniform range of numbers, as the least and the most to draw.
pub(super) fn provider(path: &Path, value: &Value) -> Result<(u32, u32), SpawnDataError> {
    let number = |value: &Value| {
        let found = value.as_u64().and_then(|n| u32::try_from(n).ok());
        found.ok_or_else(|| wrong(path, format!("`{value}` is no count")))
    };
    if value.is_number() {
        let n = number(value)?;
        return Ok((n, n));
    }
    if value["type"] != "minecraft:uniform" {
        return Err(wrong(path, format!("unknown number provider `{value}`")));
    }
    let low = number(&value["min_inclusive"])?;
    let high = number(&value["max_inclusive"])?;
    Ok((low, high.max(low)))
}
