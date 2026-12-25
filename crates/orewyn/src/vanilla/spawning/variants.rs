//! The variants of mobs with the biomes they spawn in, from `data/minecraft/<kind>_variant`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use orewyn_shared::world::BiomeRegistry;
use orewyn_shared::world::tag::Tag;
use serde_json::Value;

use super::data::{read, strip, wrong};
use super::error::SpawnDataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The types whose variant is by its `spawn_conditions`.
const KINDS: [&str; 5] = ["chicken", "cow", "frog", "pig", "wolf"];

#[derive(Debug)]
struct Condition {
    priority: i64,
    /// The biomes it holds in; `None` for everywhere.
    biomes: Option<BTreeSet<u32>>,
}

#[derive(Debug, Default)]
pub(super) struct Variants(BTreeMap<&'static str, Vec<(String, Vec<Condition>)>>);

impl Variants {
    pub(super) fn load(
        minecraft: &Path,
        biomes: &BiomeRegistry,
        tags: &BTreeMap<String, BTreeSet<u32>>,
    ) -> Result<Self, SpawnDataError> {
        let mut all = BTreeMap::new();
        for kind in KINDS {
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
            let mut variants = Vec::new();
            for path in paths {
                let json = read(&path)?;
                let name = path.file_stem().and_then(|s| s.to_str());
                let name = name.ok_or_else(|| wrong(&path, "a name that is no text"))?;
                let conditions = json["spawn_conditions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| condition(c, biomes, tags))
                    .collect::<Option<_>>()
                    .ok_or_else(|| wrong(&path, "an unknown spawn condition"))?;
                variants.push((name.to_owned(), conditions));
            }
            all.insert(kind, variants);
        }
        Ok(Self(all))
    }

    /// `VariantUtils.selectVariantToSpawn`: one of the variants of the highest priority that
    /// holds in the biome.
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

/// A condition of the type `minecraft:biome`, or one with none, which always holds.
fn condition(
    json: &Value,
    biomes: &BiomeRegistry,
    tags: &BTreeMap<String, BTreeSet<u32>>,
) -> Option<Condition> {
    let priority = json["priority"].as_i64()?;
    let when = &json["condition"];
    if when.is_null() {
        return Some(Condition {
            priority,
            biomes: None,
        });
    }
    if when["type"] != "minecraft:biome" {
        return None;
    }
    let named = when["biomes"].as_str()?;
    let members = match named.strip_prefix('#') {
        Some(tag) => tags.get(strip(tag))?.clone(),
        None => biomes.id(named).into_iter().collect(),
    };
    Some(Condition {
        priority,
        biomes: Some(members),
    })
}
