//! The tags and the spawn lists of the biomes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::category::Category;
use super::data::{Biome, Entry, Kind, read, strip, wrong};
use super::error::SpawnDataError;
use super::light::Provider;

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
    let index = |v: &Value| {
        let name = strip(v.as_str().unwrap_or_default());
        kinds
            .iter()
            .position(|k| k.name == name)
            .ok_or_else(|| wrong(&path, format!("unknown mob type `{name}`")))
    };
    let mut biome = Biome::default();
    for category in Category::ALL {
        let Some(list) = spawns["spawns_by_category"][category.name()].as_array() else {
            continue;
        };
        let entries = list
            .iter()
            .map(|e| {
                let count = provider(&path, &e["count"])?;
                Ok(Entry {
                    kind: index(&e["type"])?,
                    weight: number(&path, &e["weight"])?,
                    count: count.bounds(),
                })
            })
            .collect::<Result<_, SpawnDataError>>()?;
        biome.lists.insert(category.name(), entries);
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
            .insert(index(&Value::from(name.as_str()))?, (budget, charge));
    }
    Ok(biome)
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
