//! Reads the vanilla data that `cargo xtask extract-data` writes.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context as _, bail};
use loam_edge::{RegistrySync, VERSION_NAME};
use loam_world::{BiomeRegistry, BlockRegistry};
use serde_json::{Map, Value};

/// Reads `<data_dir>/<version>/network.json`: the synchronized registries
/// in vanilla order and the networked tags.
///
/// # Errors
///
/// Fails if the file is missing or not in the expected shape.
pub(crate) fn load(data_dir: &Path) -> anyhow::Result<RegistrySync> {
    let path = data_dir.join(VERSION_NAME).join("network.json");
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
    Ok(RegistrySync { registries, tags })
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

fn read_blocks(data_dir: &Path) -> anyhow::Result<BlockRegistry> {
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
    let blocks = Arc::new(read_blocks(data_dir)?);
    let names = sync
        .registries
        .iter()
        .find(|(n, _)| n == "minecraft:worldgen/biome")
        .map(|(_, e)| e.clone())
        .unwrap_or_default();
    Ok((blocks, BiomeRegistry::new(names)))
}
