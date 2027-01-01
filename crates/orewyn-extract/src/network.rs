//! Builds `network.json`: the data the configuration state sends.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::Value;

use super::copy::{strip_ns, tag_registries};
use serde_json::json;

/// For each synchronized registry: its entries in vanilla order.
/// For each registry with tags: each tag as a sorted list of entry IDs.
pub fn build(out: &Path, synced: &[String], report: &BTreeMap<String, Value>) -> Result<Value> {
    let data = out.join("data/minecraft");
    let mut ids: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
    let mut registries = serde_json::Map::new();
    for registry in synced {
        // Vanilla lists data pack entries from a TreeMap keyed by identifier.
        let entries = list_entries(&data.join(strip_ns(registry)))?;
        let map = entries
            .iter()
            .enumerate()
            .map(|(i, e)| Ok((e.clone(), index(i)?)))
            .collect::<Result<_>>()?;
        ids.insert(registry.clone(), map);
        registries.insert(registry.clone(), json!(entries));
    }
    for (registry, value) in report {
        let entries = value["entries"]
            .as_object()
            .context("report entry without entries")?;
        let map = entries
            .iter()
            .map(|(k, v)| {
                let id = v["protocol_id"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok());
                Ok((
                    k.clone(),
                    id.with_context(|| format!("{registry} {k}: bad protocol_id"))?,
                ))
            })
            .collect::<Result<_>>()?;
        ids.insert(registry.clone(), map);
    }

    let mut tags = serde_json::Map::new();
    let tag_root = data.join("tags");
    for registry in tag_registries(&tag_root)? {
        let full = format!("minecraft:{registry}");
        let Some(registry_ids) = ids.get(&full) else {
            continue;
        };
        let files = list_entries(&tag_root.join(&registry))?;
        let mut resolved = serde_json::Map::new();
        for tag in &files {
            let mut out_ids = BTreeSet::new();
            resolve(
                &tag_root.join(&registry),
                tag,
                registry_ids,
                &mut out_ids,
                0,
            )?;
            resolved.insert(tag.clone(), json!(out_ids));
        }
        tags.insert(full, Value::Object(resolved));
    }
    Ok(json!({ "registries": registries, "tags": tags }))
}

fn index(i: usize) -> Result<u32> {
    Ok(u32::try_from(i)?)
}

/// Lists `minecraft:<path>` for every JSON file below `dir`, sorted.
fn list_entries(dir: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    if dir.exists() {
        walk(dir, dir, &mut out)?;
    }
    out.sort();
    Ok(out)
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(base, &path, out)?;
        } else if path.extension().is_some_and(|e| e == "json") {
            let rel = path.strip_prefix(base)?.with_extension("");
            let rel = rel.to_str().context("non-UTF-8 path")?.replace('\\', "/");
            out.push(format!("minecraft:{rel}"));
        }
    }
    Ok(())
}

fn resolve(
    dir: &Path,
    tag: &str,
    ids: &BTreeMap<String, u32>,
    out: &mut BTreeSet<u32>,
    depth: u32,
) -> Result<()> {
    if depth > 64 {
        bail!("tag {tag} nests too deeply");
    }
    let file = dir.join(format!("{}.json", strip_ns(tag)));
    let json: Value =
        serde_json::from_slice(&fs::read(&file).with_context(|| format!("tag {tag}"))?)?;
    for value in json["values"].as_array().context("tag without values")? {
        let (id, required) = match value {
            Value::String(s) => (s.as_str(), true),
            Value::Object(o) => (
                o.get("id")
                    .and_then(Value::as_str)
                    .context("tag entry without id")?,
                o.get("required").and_then(Value::as_bool).unwrap_or(true),
            ),
            _ => bail!("tag {tag}: unexpected entry {value}"),
        };
        if let Some(inner) = id.strip_prefix('#') {
            resolve(dir, inner, ids, out, depth.saturating_add(1))?;
        } else if let Some(n) = ids.get(id) {
            out.insert(*n);
        } else if required {
            bail!("tag {tag}: unknown entry {id}");
        }
    }
    Ok(())
}
