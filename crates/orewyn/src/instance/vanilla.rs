//! Reads the vanilla data that `cargo xtask extract-data` writes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use crate::instance::world_providers::biome_registry;
use crate::model::RegistrySync;
use crate::version::VERSION_NAME;
use anyhow::Context as _;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, DimensionType};
use serde_json::Value;

/// Reads `<data_dir>/<version>/network.json`: the synchronized registries
/// in vanilla order and the networked tags. `blocks` is the block report, which a start reads
/// once and shares.
///
/// # Errors
/// Fails if the data is stale, missing or not in the expected shape.
pub(crate) fn load(data_dir: &Path, blocks: &BlockRegistry) -> anyhow::Result<RegistrySync> {
    let version = data_dir.join(VERSION_NAME);
    crate::extraction::check(&version)?;
    let network = files::network(data_dir)?;
    Ok(RegistrySync {
        registries: network.registries,
        builtin: builtin(data_dir)?,
        tags: network.tags,
        block_properties: block_properties(blocks)?,
        data: BTreeMap::new(),
    })
}

/// Every registry of the report, each with its names in the order of their IDs.
fn builtin(data_dir: &Path) -> anyhow::Result<Vec<(String, Vec<String>)>> {
    let report = files::report(data_dir)?;
    let registries = report.0.into_iter().map(|(registry, mut entries)| {
        entries.sort_by_key(|(_, id)| *id);
        (registry, entries.into_iter().map(|(n, _)| n).collect())
    });
    Ok(registries.collect())
}

/// The property names of each block of the block report.
fn block_properties(blocks: &BlockRegistry) -> anyhow::Result<BTreeMap<String, BTreeSet<String>>> {
    let mut out = BTreeMap::<String, BTreeSet<String>>::new();
    for id in 0..u32::try_from(blocks.state_count())? {
        let (Some(name), Some(state)) = (blocks.block_name(id), blocks.state(id)) else {
            continue;
        };
        let names = out.entry(name.to_owned()).or_default();
        names.extend(state.pairs().map(|(key, _)| key.to_owned()));
    }
    Ok(out)
}

/// Reads the item registry of `<data_dir>/<version>/reports/registries.json`:
/// each item name with its ID.
///
/// # Errors
/// Fails if the file is missing or not in the expected shape.
pub(crate) fn items(data_dir: &Path) -> anyhow::Result<BTreeMap<String, i32>> {
    registry_ids(data_dir, "minecraft:item")
}

mod added;
pub(crate) mod files;
mod plugins;
mod statistics;
mod tags;

pub(crate) use statistics::statistic_keys;
pub(crate) use tags::{Data, check, loot, read, read_with};

/// The ID of each map decoration type, which the markers of filled maps name.
///
/// # Errors
/// Fails if the registry report is missing or not in the expected shape.
pub(crate) fn map_rules(data_dir: &Path) -> anyhow::Result<crate::model::map::MapRules> {
    Ok(crate::model::map::MapRules {
        markers: registry_ids(data_dir, "minecraft:map_decoration_type")?,
    })
}

/// The IDs of the registry report that the edge sends.
#[cfg(feature = "java")]
pub(crate) struct EdgeIds {
    /// `minecraft:player` in the entity type registry.
    pub player_type: i32,
    /// Those of the statistics.
    pub statistics: crate::model::statistics::StatIds,
}

#[cfg(feature = "java")]
pub(crate) fn edge_ids(data_dir: &Path) -> anyhow::Result<EdgeIds> {
    Ok(EdgeIds {
        player_type: player_type(data_dir)?,
        statistics: statistics::statistic_ids(data_dir)?,
    })
}

/// The entity type ID of a player.
#[cfg(feature = "java")]
fn player_type(data_dir: &Path) -> anyhow::Result<i32> {
    registry_ids(data_dir, "minecraft:entity_type")?
        .get("minecraft:player")
        .copied()
        .context("the registry report has no `minecraft:player` entity type")
}

/// Reads a file that `cargo xtask extract-data` wrote.
pub(crate) fn extracted(path: &Path) -> anyhow::Result<String> {
    std::fs::read_to_string(path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))
}

/// Reads a JSON file that `cargo xtask extract-data` wrote.
pub(crate) fn json(path: &Path) -> anyhow::Result<Value> {
    serde_json::from_str(&extracted(path)?).with_context(|| path.display().to_string())
}

/// The protocol ID of each entry of one registry of the report.
fn registry_ids(data_dir: &Path, registry: &str) -> anyhow::Result<BTreeMap<String, i32>> {
    let report = files::report(data_dir)?;
    Ok(files::entries_of(&report, registry)?
        .iter()
        .cloned()
        .collect())
}

/// The dimension type `id` of the data.
pub(crate) fn read_dimension_type(data_dir: &Path, id: &str) -> anyhow::Result<DimensionType> {
    let (namespace, name) = id.split_once(':').unwrap_or(("minecraft", id));
    let path = data_dir
        .join(VERSION_NAME)
        .join("data")
        .join(namespace)
        .join("dimension_type")
        .join(format!("{name}.json"));
    let text = extracted(&path)?;
    DimensionType::from_json(id, &text).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))
}

/// The block states of the vanilla block report, from the prepared data file when it fits.
pub(crate) fn read_blocks(data_dir: &Path) -> anyhow::Result<BlockRegistry> {
    crate::instance::prepared::keep(data_dir, &crate::instance::prepared::BLOCKS, || {
        let path = data_dir.join(VERSION_NAME).join("reports/blocks.json");
        let text = extracted(&path)?;
        BlockRegistry::from_report(&text).with_context(|| path.display().to_string())
    })
}

/// The block states of `blocks` with their block entities, and the biomes of `sync`.
pub(crate) fn registries(
    data_dir: &Path,
    blocks: &BlockRegistry,
    sync: &RegistrySync,
) -> anyhow::Result<(Arc<BlockRegistry>, BiomeRegistry)> {
    let types = registry_ids(data_dir, "minecraft:block_entity_type")?;
    let of_blocks = crate::instance::commands::vanilla_data::block_entities(data_dir);
    let blocks = blocks.clone().with_block_entities(types, of_blocks);
    let blocks = Arc::new(blocks);
    Ok((blocks, biome_registry(sync)))
}
