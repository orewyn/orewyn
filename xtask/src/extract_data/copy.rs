//! Copying generator output, and the registry lists that choose what to copy.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Deserialize)]
struct RegistriesSchema {
    synchronized: Vec<SynchronizedEntry>,
}

#[derive(Deserialize)]
struct SynchronizedEntry {
    versions: [u32; 2],
    registries: Vec<String>,
}

pub fn synchronized_registries(root: &Path, protocol: u32) -> Result<Vec<String>> {
    let path = root.join("schema/java/registries.toml");
    let schema: RegistriesSchema = toml::from_str(&fs::read_to_string(&path)?)?;
    schema
        .synchronized
        .into_iter()
        .find(|e| e.versions[0] <= protocol && protocol <= e.versions[1])
        .map(|e| e.registries)
        .with_context(|| format!("{} has no entry for protocol {protocol}", path.display()))
}

/// Registry paths (such as `block` or `worldgen/biome`) that have a tags directory.
pub fn tag_registries(tags: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    collect_tag_dirs(tags, tags, &mut out)?;
    out.sort();
    Ok(out)
}

pub fn collect_tag_dirs(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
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

pub fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    let mut entries: Vec<PathBuf> = fs::read_dir(src)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        let target = dst.join(path.file_name().context("no file name")?);
        if path.is_dir() {
            copy_dir(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}
