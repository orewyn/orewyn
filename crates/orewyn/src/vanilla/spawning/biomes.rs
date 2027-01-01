//! The tags and the spawn lists of the biomes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use super::Category;
use super::data::{Biome, Entry, Kind, read, strip, wrong};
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

/// The natural spawns of a biome: the attribute lies over an empty list.
pub(super) fn biome(minecraft: &Path, name: &str, kinds: &[Kind]) -> Result<Biome, SpawnDataError> {
    let path = minecraft
        .join("worldgen/biome")
        .join(format!("{}.json", name.trim_start_matches("minecraft:")));
    // A biome of a datapack that is not in the vanilla data spawns nothing.
    if !path.exists() {
        return Ok(Biome::default());
    }
    let json = read(&path)?;
    let spawns = &json["attributes"]["minecraft:gameplay/natural_mob_spawns"]["argument"];
    let chance = &json["attributes"]["minecraft:gameplay/creature_world_gen_spawn_probability"];
    let mut biome = Biome {
        // No value for the chance of animals in a new chunk.
        animals: chance.as_f64().map_or(0.1, d2f),
        ..Biome::default()
    };
    for category in Category::ALL {
        let list = &spawns["spawns_by_category"][category.name()];
        if !list.is_null() {
            biome
                .lists
                .insert(category.name(), entries(&path, list, kinds)?);
        }
    }
    for (name, cost) in spawns["spawn_costs"].as_object().into_iter().flatten() {
        let budget = cost["energy_budget"].as_f64();
        let (Some(budget), Some(charge)) = (budget, cost["charge"].as_f64()) else {
            return Err(wrong(
                &path,
                format!("the cost of `{name}` is not two numbers"),
            ));
        };
        biome
            .costs
            .insert(index(&path, name, kinds)?, (budget, charge));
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

/// A spawn list, as biomes and structures write it.
pub(super) fn entries(
    path: &Path,
    list: &Value,
    kinds: &[Kind],
) -> Result<Vec<Entry>, SpawnDataError> {
    let list = list
        .as_array()
        .ok_or_else(|| wrong(path, "a spawn list is no list"))?;
    list.iter()
        .map(|e| {
            let count = provider(path, &e["count"])?;
            Ok(Entry {
                kind: index(path, e["type"].as_str().unwrap_or_default(), kinds)?,
                rule: None,
                weight: number(path, &e["weight"])?,
                count,
            })
        })
        .collect()
}

fn number(path: &Path, value: &Value) -> Result<u32, SpawnDataError> {
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| wrong(path, format!("`{value}` is no count")))
}

/// A number, or a uniform range of numbers, as the least and the most to draw.
pub(super) fn provider(path: &Path, value: &Value) -> Result<(u32, u32), SpawnDataError> {
    if value.is_number() {
        let n = number(path, value)?;
        return Ok((n, n));
    }
    if value["type"] != "minecraft:uniform" {
        return Err(wrong(path, format!("unknown number provider `{value}`")));
    }
    let low = number(path, &value["min_inclusive"])?;
    let high = number(path, &value["max_inclusive"])?;
    Ok((low, high.max(low)))
}
