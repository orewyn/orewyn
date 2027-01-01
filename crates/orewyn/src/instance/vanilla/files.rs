//! The vanilla files that a start reads more than once, or in great number, each from the
//! prepared data file when it fits.

use std::path::Path;

use anyhow::{Context as _, bail};
use orewyn_datapack::VanillaFiles;
use orewyn_model::model::{NetworkData, RegistryReport};
use serde_json::{Map, Value};

use crate::instance::prepared::{self, CONTENT, LOOT, NETWORK, REPORT};
use crate::vanilla::loot::LootFiles;
use crate::version::VERSION_NAME;

/// The entries of `registry`.
pub(super) fn entries_of<'a>(
    report: &'a RegistryReport,
    registry: &str,
) -> anyhow::Result<&'a [(String, i32)]> {
    let found = report.0.iter().find(|(name, _)| name == registry);
    let (_, entries) =
        found.with_context(|| format!("the registry report has no {registry} registry"))?;
    Ok(entries)
}

pub(crate) fn read_report(version: &Path) -> anyhow::Result<RegistryReport> {
    let path = version.join("reports/registries.json");
    let report = super::json(&path)?;
    let registries = report
        .as_object()
        .context("the registry report is no object")?;
    registries
        .iter()
        .map(|(name, registry)| Ok((name.clone(), entries(name, registry)?)))
        .collect::<anyhow::Result<_>>()
        .map(RegistryReport)
}

/// The names and protocol IDs of one registry of the report.
fn entries(name: &str, registry: &Value) -> anyhow::Result<Vec<(String, i32)>> {
    let entries = registry
        .get("entries")
        .and_then(Value::as_object)
        .with_context(|| format!("the registry report has no {name} registry"))?;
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

pub(crate) fn read_network(version: &Path) -> anyhow::Result<NetworkData> {
    let path = version.join("network.json");
    let doc = super::json(&path)?;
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
    Ok(NetworkData { registries, tags })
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

/// `network.json` of the data.
pub(super) fn network(data_dir: &Path) -> anyhow::Result<NetworkData> {
    prepared::keep(data_dir, &NETWORK, || {
        read_network(&data_dir.join(VERSION_NAME))
    })
}

/// `reports/registries.json` of the data.
///
/// ponytail: each caller reads the section again. Keep one table for all of them, as
/// `prepared::states` does, when the start is near its budget.
pub(super) fn report(data_dir: &Path) -> anyhow::Result<RegistryReport> {
    prepared::keep(data_dir, &REPORT, || {
        read_report(&data_dir.join(VERSION_NAME))
    })
}

/// The tag and recipe files of the data.
pub(super) fn recipes_and_tags(data_dir: &Path) -> anyhow::Result<VanillaFiles> {
    prepared::keep(data_dir, &CONTENT, || {
        Ok(VanillaFiles::read(&data_dir.join(VERSION_NAME))?)
    })
}

/// What the loot tables are made from.
pub(super) fn loot(data_dir: &Path) -> anyhow::Result<LootFiles> {
    prepared::keep(data_dir, &LOOT, || {
        Ok(LootFiles::read(&data_dir.join(VERSION_NAME))?)
    })
}
