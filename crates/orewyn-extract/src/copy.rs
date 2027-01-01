//! Copying generator output, and the registry lists that choose what to copy.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

const SCHEMA: &str = include_str!("../../../schema/java/registries.toml");

#[derive(Deserialize)]
struct RegistriesSchema {
    synchronized: Vec<SynchronizedEntry>,
}

#[derive(Deserialize)]
struct SynchronizedEntry {
    versions: [u32; 2],
    registries: Vec<String>,
}

/// The registries that protocol `protocol` sends to clients.
pub fn synchronized_registries(protocol: u32) -> Result<Vec<String>> {
    let schema: RegistriesSchema = toml::from_str(SCHEMA)?;
    schema
        .synchronized
        .into_iter()
        .find(|e| e.versions[0] <= protocol && protocol <= e.versions[1])
        .map(|e| e.registries)
        .with_context(|| format!("no synchronized registries for protocol {protocol}"))
}

/// Registry paths (such as `block` or `worldgen/biome`) that have a tags directory.
pub fn tag_registries(tags: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    collect_tag_dirs(tags, tags, &mut out)?;
    out.sort();
    Ok(out)
}

fn collect_tag_dirs(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
    let mut subdirs = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            subdirs.push(path);
        }
    }
    let rel = dir
        .strip_prefix(base)?
        .to_str()
        .context("non-UTF-8 path")?
        .replace('\\', "/");
    // A tag registry is `worldgen/<name>` or a top-level directory; nested
    // directories inside it are tag paths such as `block/mineable`.
    let depth = rel.split('/').filter(|s| !s.is_empty()).count();
    let is_registry = depth == 1 && rel != "worldgen" || depth == 2 && rel.starts_with("worldgen/");
    if is_registry {
        out.push(rel);
        return Ok(());
    }
    for sub in subdirs {
        collect_tag_dirs(base, &sub, out)?;
    }
    Ok(())
}

pub fn strip_ns(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}
