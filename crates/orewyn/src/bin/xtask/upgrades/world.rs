//! Reading the region files of a world, in the old layout or the current one.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::{REGION_CHUNKS, RegionFile};

pub type Chunks = BTreeMap<(i32, i32), NbtCompound>;

/// Server properties of every upgrade run: a paused server does not generate.
pub const PROPERTIES: &str = "pause-when-empty-seconds=-1\n";

/// The overworld's region folder: at the world's root until 26.1, under
/// `dimensions/` since.
pub fn overworld(world: &Path) -> PathBuf {
    let current = world.join("dimensions/minecraft/overworld/region");
    if current.exists() {
        current
    } else {
        world.join("region")
    }
}

/// Every chunk that the region files in `region` store; none if it is missing.
pub fn chunks(region: &Path) -> Result<Chunks> {
    let mut out = Chunks::new();
    if !region.exists() {
        return Ok(out);
    }
    for entry in fs::read_dir(region)? {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "mca") || fs::metadata(&path)?.len() == 0 {
            continue;
        }
        let mut file = RegionFile::open(&path)?;
        let (rx, rz) = file.region();
        for (x, z) in file.chunks() {
            let chunk = file.read_nbt(x, z)?.context("a listed chunk vanished")?;
            out.insert((rx * REGION_CHUNKS + x, rz * REGION_CHUNKS + z), chunk);
        }
    }
    Ok(out)
}

/// Whether the chunk finished generating. The key was `Status` until 1.20.
pub fn is_full(chunk: &NbtCompound) -> bool {
    ["Status", "status"]
        .iter()
        .find_map(|key| chunk.get(key).and_then(Nbt::as_str))
        .is_some_and(|s| s.trim_start_matches("minecraft:") == "full")
}

/// The `DataVersion` of the chunks.
pub fn data_versions(chunks: &Chunks) -> Vec<i32> {
    let mut out: Vec<i32> = chunks
        .values()
        .filter_map(|c| match c.get("DataVersion") {
            Some(Nbt::Int(v)) => Some(*v),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}
