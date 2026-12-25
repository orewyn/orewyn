//! What the cycle reads from the vanilla data.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use orewyn_shared::world::{BiomeRegistry, BlockRegistry};
use serde::Deserialize;
use serde_json::Value;

use super::Category;
use super::biomes::{biome, every_tag, tag};
use super::error::SpawnDataError;
use super::kinds::Traits;
use super::light::Light;
use super::structures::{self, Structure};
use super::tags::{BIOME_TAGS, BLOCK_TAGS, MORE_BLOCK_TAGS};
use super::variants::Variants;

/// One mob type.
#[derive(Debug)]
pub(super) struct Kind {
    pub name: String,
    pub category: Category,
    pub width: f64,
    pub height: f64,
    /// Whether it spawns farther from players than it despawns.
    pub far: bool,
    /// Its bit in the sets of a block kind.
    pub bit: u128,
    pub traits: Traits,
}

/// What a block state is to the cycle.
#[derive(Debug, Clone, Copy)]
pub(super) struct Block {
    /// The types that may stand on it.
    pub on: u128,
    /// The types that may stand in it.
    pub inside: u128,
    pub flags: u8,
}

pub(super) const CONDUCTOR: u8 = 1;
pub(super) const WATER: u8 = 2;
pub(super) const LAVA: u8 = 4;
pub(super) const AIR: u8 = 8;

/// One entry of the spawn list of a biome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Entry {
    /// The index of the type.
    pub kind: usize,
    /// The plugin rule it comes from, by its index in the cycle's rules.
    pub rule: Option<usize>,
    pub weight: u32,
    pub count: (u32, u32),
}

/// The natural spawns of one biome.
#[derive(Debug, Default)]
pub(super) struct Biome {
    pub lists: BTreeMap<&'static str, Vec<Entry>>,
    /// The energy budget and charge of the types that have a cost, by type.
    pub costs: BTreeMap<usize, (f64, f64)>,
    /// The chance of one more herd of animals in a newly generated chunk.
    pub animals: f32,
}

#[derive(Debug)]
pub(super) struct Data {
    pub kinds: Vec<Kind>,
    blocks: Vec<Block>,
    states: Vec<u16>,
    /// By biome ID.
    pub biomes: Vec<Biome>,
    /// The block tags that the rules name, as block names.
    pub block_tags: BTreeMap<&'static str, BTreeSet<String>>,
    /// The biome tags that the rules name, as biome IDs.
    pub biome_tags: BTreeMap<&'static str, BTreeSet<u32>>,
    /// Every biome tag, as biome IDs, for the rules of plugins.
    pub all_biome_tags: BTreeMap<String, BTreeSet<u32>>,
    /// The biome names, by biome ID.
    pub biome_names: Vec<String>,
    pub light: Light,
    /// The variants that are by the biome.
    pub variants: Variants,
    /// The structures with spawn overrides, by name.
    pub structures: BTreeMap<String, Structure>,
}

#[derive(Deserialize)]
struct Report {
    types: Vec<RawType>,
    kinds: Vec<RawBlock>,
    states: Vec<u16>,
}

#[derive(Deserialize)]
struct RawType {
    name: String,
    category: String,
    width: f64,
    height: f64,
    far: bool,
}

#[derive(Deserialize)]
struct RawBlock {
    on: String,
    inside: String,
    flags: u8,
}

pub(super) fn read(path: &Path) -> Result<Value, SpawnDataError> {
    let bytes = std::fs::read(path).map_err(|source| SpawnDataError::Read {
        path: path.to_owned(),
        source,
    })?;
    serde_json::from_slice(&bytes).map_err(|e| wrong(path, e.to_string()))
}

pub(super) fn wrong(path: &Path, reason: impl Into<String>) -> SpawnDataError {
    SpawnDataError::Content {
        path: path.to_owned(),
        reason: reason.into(),
    }
}

impl Data {
    pub(super) fn load(
        dir: &Path,
        blocks: &BlockRegistry,
        biomes: &BiomeRegistry,
    ) -> Result<Self, SpawnDataError> {
        let path = dir.join("reports/spawn.json");
        let report: Report =
            serde_json::from_value(read(&path)?).map_err(|e| wrong(&path, e.to_string()))?;
        let kinds = kinds(&path, report.types)?;
        let bits =
            |hex: &str| u128::from_str_radix(hex, 16).map_err(|e| wrong(&path, e.to_string()));
        let block_kinds = report
            .kinds
            .iter()
            .map(|b| {
                Ok(Block {
                    on: bits(&b.on)?,
                    inside: bits(&b.inside)?,
                    flags: b.flags,
                })
            })
            .collect::<Result<Vec<_>, SpawnDataError>>()?;
        let known = |&s: &u16| usize::from(s) < block_kinds.len();
        if !report.states.iter().all(known) {
            return Err(wrong(&path, "a state names a kind that is not listed"));
        }
        let minecraft = dir.join("data/minecraft");
        let names: Vec<String> = blocks.block_names().to_vec();
        let block_tags = BLOCK_TAGS
            .into_iter()
            .chain(MORE_BLOCK_TAGS)
            .map(|t| Ok((t, tag(&minecraft.join("tags/block"), t, &names)?)))
            .collect::<Result<_, SpawnDataError>>()?;
        let biome_names: Vec<String> = (0..biomes.len())
            .filter_map(|i| u32::try_from(i).ok())
            .filter_map(|i| biomes.name(i).map(str::to_owned))
            .collect();
        let biome_tags = BIOME_TAGS
            .into_iter()
            .map(|t| {
                let members = tag(&minecraft.join("tags/worldgen/biome"), t, &biome_names)?;
                Ok((t, members.iter().filter_map(|n| biomes.id(n)).collect()))
            })
            .collect::<Result<_, SpawnDataError>>()?;
        let all_biome_tags: BTreeMap<String, BTreeSet<u32>> =
            every_tag(&minecraft.join("tags/worldgen/biome"), &biome_names)?
                .into_iter()
                .map(|(t, members)| (t, members.iter().filter_map(|n| biomes.id(n)).collect()))
                .collect();
        let variants = Variants::load(&minecraft, biomes, &all_biome_tags)?;
        let biomes = biome_names
            .iter()
            .map(|name| biome(&minecraft, name, &kinds))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            light: Light::load(&minecraft)?,
            variants,
            structures: structures::load(&minecraft, &kinds)?,
            kinds,
            blocks: block_kinds,
            states: report.states,
            biomes,
            block_tags,
            biome_tags,
            all_biome_tags,
            biome_names,
        })
    }

    /// The type of a name.
    pub(super) fn kind(&self, name: &str) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.name == name)
    }

    /// What a block state is; an unknown state is air that no mob may use.
    pub(super) fn block(&self, state: u32) -> Block {
        let kind = self.states.get(state as usize).copied().unwrap_or_default();
        self.blocks
            .get(usize::from(kind))
            .copied()
            .unwrap_or(Block {
                on: 0,
                inside: 0,
                flags: AIR,
            })
    }
}

/// A name without its namespace, as the kernel names entity types.
pub(super) fn strip(name: &str) -> &str {
    name.trim_start_matches("minecraft:")
}

fn kinds(path: &Path, raw: Vec<RawType>) -> Result<Vec<Kind>, SpawnDataError> {
    if raw.len() > 128 {
        return Err(wrong(path, "more than 128 mob types"));
    }
    raw.into_iter()
        .zip(0..)
        .map(|(t, i): (RawType, u32)| {
            let category = Category::by_name(&t.category)
                .ok_or_else(|| wrong(path, format!("unknown category `{}`", t.category)))?;
            Ok(Kind {
                traits: Traits::of(strip(&t.name), category),
                name: strip(&t.name).to_owned(),
                category,
                width: t.width,
                height: t.height,
                far: t.far,
                bit: 1 << i,
            })
        })
        .collect()
}
