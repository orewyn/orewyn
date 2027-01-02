//! The variants of mobs with the biomes they spawn in, from `data/minecraft/<kind>_variant`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use orewyn_shared::world::BiomeRegistry;
use orewyn_shared::world::tag::Tag;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::data::{read, strip, wrong};
use super::error::SpawnDataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The types whose variant is by its `spawn_conditions`.
const KINDS: [&str; 5] = ["chicken", "cow", "frog", "pig", "wolf"];
const UNKNOWN: &str = "an unknown spawn condition";

#[derive(Debug)]
struct Condition {
    priority: i64,
    /// The biomes it holds in; `None` for everywhere.
    biomes: Option<BTreeSet<u32>>,
}

#[derive(Debug, Default)]
pub(super) struct Variants(BTreeMap<&'static str, Vec<(String, Vec<Condition>)>>);

/// A `spawn_conditions` entry: its priority, and its biome or `#` tag, or everywhere.
#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub(super) struct RawCondition {
    priority: i64,
    biomes: Option<String>,
}

/// The variants of each of [`KINDS`], in its order, each by its name.
pub(super) type RawVariants = Vec<Vec<(String, Vec<RawCondition>)>>;

/// Reads `data/minecraft/<kind>_variant`.
pub(super) fn read_variants(minecraft: &Path) -> Result<RawVariants, SpawnDataError> {
    let of_kind = |kind| {
        let dir = minecraft.join(format!("{kind}_variant"));
        let mut paths = std::fs::read_dir(&dir)
            .and_then(|entries| {
                entries
                    .map(|e| e.map(|e| e.path()))
                    .collect::<std::io::Result<Vec<_>>>()
            })
            .map_err(|source| SpawnDataError::Read {
                path: dir.clone(),
                source,
            })?;
        paths.sort();
        paths.iter().map(|path| read_variant(path)).collect()
    };
    KINDS.into_iter().map(of_kind).collect()
}

fn read_variant(path: &Path) -> Result<(String, Vec<RawCondition>), SpawnDataError> {
    let json = read(path)?;
    let name = path.file_stem().and_then(|s| s.to_str());
    let name = name.ok_or_else(|| wrong(path, "a name that is no text"))?;
    let conditions = json["spawn_conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(raw_condition)
        .collect::<Option<_>>()
        .ok_or_else(|| wrong(path, UNKNOWN))?;
    Ok((name.to_owned(), conditions))
}

/// A condition of the type `minecraft:biome`, or one with none, which always holds.
fn raw_condition(json: &Value) -> Option<RawCondition> {
    let priority = json["priority"].as_i64()?;
    let when = &json["condition"];
    let biomes = if when.is_null() {
        None
    } else if when["type"] == "minecraft:biome" {
        Some(when["biomes"].as_str()?.to_owned())
    } else {
        return None;
    };
    Some(RawCondition { priority, biomes })
}

impl Variants {
    /// `raw` with its biomes and biome tags as IDs.
    pub(super) fn new(
        minecraft: &Path,
        raw: RawVariants,
        biomes: &BiomeRegistry,
        tags: &BTreeMap<String, BTreeSet<u32>>,
    ) -> Result<Self, SpawnDataError> {
        let mut all = BTreeMap::new();
        for (kind, raw) in KINDS.into_iter().zip(raw) {
            let mut variants = Vec::new();
            for (name, conditions) in raw {
                let conditions = conditions.into_iter();
                let conditions = conditions
                    .map(|c| condition(c, biomes, tags))
                    .collect::<Option<_>>()
                    .ok_or_else(|| {
                        let dir = minecraft.join(format!("{kind}_variant"));
                        wrong(&dir.join(format!("{name}.json")), UNKNOWN)
                    })?;
                variants.push((name, conditions));
            }
            all.insert(kind, variants);
        }
        Ok(Self(all))
    }

    /// One of the variants of the highest priority that holds in the biome.
    pub(super) fn pick(
        &self,
        kind: &str,
        biome: Option<u32>,
        random: &mut LegacyRandom,
    ) -> Option<Tag> {
        let holds = |c: &&Condition| {
            c.biomes
                .as_ref()
                .is_none_or(|b| biome.is_some_and(|id| b.contains(&id)))
        };
        let matching: Vec<(i64, &str)> = self
            .0
            .get(kind)?
            .iter()
            .filter_map(|(name, conditions)| {
                let priority = conditions.iter().filter(holds).map(|c| c.priority).max()?;
                Some((priority, name.as_str()))
            })
            .collect();
        let highest = matching.iter().map(|m| m.0).max()?;
        let best: Vec<&str> = matching
            .iter()
            .filter(|m| m.0 == highest)
            .map(|m| m.1)
            .collect();
        let at = random.next_int_bounded(i32::try_from(best.len()).ok()?);
        best.get(usize::try_from(at).ok()?)
            .map(|name| Tag::String((*name).to_owned()))
    }
}

fn condition(
    raw: RawCondition,
    biomes: &BiomeRegistry,
    tags: &BTreeMap<String, BTreeSet<u32>>,
) -> Option<Condition> {
    let members = match raw.biomes {
        None => None,
        Some(named) => Some(match named.strip_prefix('#') {
            Some(tag) => tags.get(strip(tag))?.clone(),
            None => biomes.id(&named).into_iter().collect(),
        }),
    };
    Some(Condition {
        priority: raw.priority,
        biomes: members,
    })
}
