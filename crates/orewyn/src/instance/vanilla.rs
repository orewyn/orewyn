//! Reads the vanilla data that `cargo xtask extract-data` writes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use crate::model::RegistrySync;
use crate::version::VERSION_NAME;
use anyhow::{Context as _, bail};
use orewyn_datapack::Content;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, DimensionType};
use serde_json::{Map, Value};

/// Reads `<data_dir>/<version>/network.json`: the synchronized registries
/// in vanilla order and the networked tags.
///
/// # Errors
/// Fails if the data is stale, missing or not in the expected shape.
pub(crate) fn load(data_dir: &Path) -> anyhow::Result<RegistrySync> {
    let version = data_dir.join(VERSION_NAME);
    crate::extraction::check(&version)?;
    let path = version.join("network.json");
    let text = std::fs::read_to_string(&path).with_context(|| {
        format!(
            "reading {}: run `cargo xtask extract-data` first, or set `data-dir`",
            path.display()
        )
    })?;
    let doc: Value = serde_json::from_str(&text).with_context(|| path.display().to_string())?;
    let registries = object(&doc, "registries")?
        .iter()
        .map(|(name, entries)| Ok((name.clone(), strings(entries)?)))
        .collect::<anyhow::Result<_>>()?;
    let tags = object(&doc, "tags")?
        .iter()
        .map(|(registry, tags)| {
            let tags = tags
                .as_object()
                .context("tags of a registry must be an object")?
                .iter()
                .map(|(tag, ids)| Ok((tag.clone(), ids_of(ids)?)))
                .collect::<anyhow::Result<_>>()?;
            Ok((registry.clone(), tags))
        })
        .collect::<anyhow::Result<_>>()
        .with_context(|| path.display().to_string())?;
    Ok(RegistrySync {
        registries,
        builtin: builtin(data_dir)?,
        tags,
        block_properties: block_properties(data_dir)?,
    })
}

/// Every registry of the report, each with its names in the order of their IDs.
fn builtin(data_dir: &Path) -> anyhow::Result<Vec<(String, Vec<String>)>> {
    let report = report(data_dir)?;
    let registries = report
        .as_object()
        .context("the registry report is no object")?;
    registries
        .keys()
        .map(|registry| {
            let mut entries: Vec<_> = entries(&report, registry)?.into_iter().collect();
            entries.sort_by_key(|(_, id)| *id);
            Ok((
                registry.clone(),
                entries.into_iter().map(|(n, _)| n).collect(),
            ))
        })
        .collect()
}

/// The property names of each block of the block report.
fn block_properties(data_dir: &Path) -> anyhow::Result<BTreeMap<String, BTreeSet<String>>> {
    let blocks = read_blocks(data_dir)?;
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

mod statistics;
mod tags;

pub(crate) use statistics::statistic_keys;
pub(crate) use tags::read;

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

/// `reports/registries.json`.
fn report(data_dir: &Path) -> anyhow::Result<Value> {
    let path = data_dir.join(VERSION_NAME).join("reports/registries.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    serde_json::from_str(&text).with_context(|| path.display().to_string())
}

/// The protocol ID of each entry of one registry of the report.
fn entries(report: &Value, registry: &str) -> anyhow::Result<BTreeMap<String, i32>> {
    let entries = report
        .get(registry)
        .and_then(|r| r.get("entries"))
        .and_then(Value::as_object)
        .with_context(|| format!("the registry report has no {registry} registry"))?;
    entries
        .iter()
        .map(|(name, entry)| {
            let id = entry
                .get("protocol_id")
                .and_then(Value::as_i64)
                .and_then(|id| i32::try_from(id).ok())
                .with_context(|| format!("{name} has no protocol_id"))?;
            Ok((name.clone(), id))
        })
        .collect()
}

fn registry_ids(data_dir: &Path, registry: &str) -> anyhow::Result<BTreeMap<String, i32>> {
    entries(&report(data_dir)?, registry)
}

fn object<'a>(doc: &'a Value, key: &str) -> anyhow::Result<&'a Map<String, Value>> {
    doc.get(key)
        .and_then(Value::as_object)
        .with_context(|| format!("network.json has no {key:?} object"))
}

fn strings(v: &Value) -> anyhow::Result<Vec<String>> {
    let Some(items) = v.as_array() else {
        bail!("registry entries must be an array");
    };
    items
        .iter()
        .map(|e| {
            e.as_str()
                .map(str::to_owned)
                .context("entry must be a string")
        })
        .collect()
}

fn ids_of(v: &Value) -> anyhow::Result<Vec<i32>> {
    let Some(items) = v.as_array() else {
        bail!("tag entries must be an array");
    };
    items
        .iter()
        .map(|e| {
            e.as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .context("tag entry must be a registry ID")
        })
        .collect()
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
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    DimensionType::from_json(id, &text).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))
}

/// The block states of the vanilla block report.
pub(crate) fn read_blocks(data_dir: &Path) -> anyhow::Result<BlockRegistry> {
    let path = data_dir.join(VERSION_NAME).join("reports/blocks.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    BlockRegistry::from_report(&text).with_context(|| path.display().to_string())
}

/// The block states and biomes of the extracted version.
pub(crate) fn registries(
    data_dir: &Path,
    sync: &RegistrySync,
) -> anyhow::Result<(Arc<BlockRegistry>, BiomeRegistry)> {
    let block_entity_types = registry_ids(data_dir, "minecraft:block_entity_type")?;
    let blocks = read_blocks(data_dir)?.with_block_entity_types(block_entity_types);
    let blocks = Arc::new(blocks);
    let names = sync
        .registries
        .iter()
        .find(|(n, _)| n == "minecraft:worldgen/biome")
        .map(|(_, e)| e.clone())
        .unwrap_or_default();
    Ok((blocks, BiomeRegistry::new(names)))
}

/// The loot tables of blocks, containers and plugins. The plugin host reads them at the start.
pub(crate) fn loot(
    data_dir: &Path,
    content: &Arc<Content>,
) -> Arc<dyn orewyn_shared::world::loot::LootBook> {
    let dir = data_dir.join(VERSION_NAME);
    let book = crate::vanilla::loot::Book::new(dir);
    Arc::new(book.with_content(Arc::clone(content)))
}

/// The path report that `cargo xtask extract-data` writes, for `host:paths`.
pub(crate) fn path_report(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join(VERSION_NAME).join("reports/path.json")
}
