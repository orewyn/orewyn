//! The tags and the spawn lists of the biomes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::Category;
use super::data::{Biome, Entry, Kind, read, strip, wrong};
use super::error::SpawnDataError;
use super::light::Provider;
use crate::vanilla::worldgen::math::java::d2f;

/// The members of a tag, with the tags it names, each `namespace:name`.
pub(super) fn tag(
    dir: &Path,
    name: &str,
    known: &[String],
) -> Result<BTreeSet<String>, SpawnDataError> {
    let path: PathBuf = dir.join(format!("{name}.json"));
    let json = read(&path)?;
    let values = json["values"]
        .as_array()
        .ok_or_else(|| wrong(&path, "no `values`"))?;
    let mut members = BTreeSet::new();
    for value in values {
        // An entry is a name, or `{"id": …, "required": …}`.
        let id = value.as_str().or_else(|| value["id"].as_str());
        let id = id.ok_or_else(|| wrong(&path, "an entry without an ID"))?;
        match id.strip_prefix('#') {
            Some(other) => {
                let other = other.trim_start_matches("minecraft:");
                members.extend(tag(dir, other, known)?);
            }
            None if known.iter().any(|k| k == id) => {
                members.insert(id.to_owned());
            }
            None => {}
        }
    }
    Ok(members)
}

/// Every tag under `dir` by its name, such as `has_structure/igloo`.
pub(super) fn every_tag(
    dir: &Path,
    known: &[String],
) -> Result<BTreeMap<String, BTreeSet<String>>, SpawnDataError> {
    let mut names = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let read_error = |source| SpawnDataError::Read {
            path: folder.clone(),
            source,
        };
        for entry in std::fs::read_dir(&folder).map_err(read_error)? {
            let path = entry.map_err(read_error)?.path();
            if path.is_dir() {
                folders.push(path);
            } else if let Ok(relative) = path.with_extension("").strip_prefix(dir) {
                names.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    names
        .into_iter()
        .map(|name| {
            let members = tag(dir, &name, known)?;
            Ok((name, members))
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
        // `EnvironmentAttributes.CREATURE_WORLD_GEN_SPAWN_PROBABILITY` without a value.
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
                count: count.bounds(),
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

/// A number, or a uniform range of numbers.
pub(super) fn provider(path: &Path, value: &Value) -> Result<Provider, SpawnDataError> {
    if value.is_number() {
        let n = number(path, value)?;
        return Ok(Provider::new(n, n));
    }
    if value["type"] != "minecraft:uniform" {
        return Err(wrong(path, format!("unknown number provider `{value}`")));
    }
    let low = number(path, &value["min_inclusive"])?;
    let high = number(path, &value["max_inclusive"])?;
    Ok(Provider::new(low, high))
}
