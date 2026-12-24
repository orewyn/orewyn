//! What the block parity checks share.

#![allow(clippy::unwrap_used, reason = "test helpers")]

pub mod canonical;
pub mod layout;

pub use crate::common::recordings;
use orewyn::protocol::{Nbt, NbtCompound, NbtList};

use std::path::PathBuf;

use orewyn::storage::anvil::{ChunkCodec, Registries};
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Dimension};

pub fn vanilla_dir() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let mut versions: Vec<_> = std::fs::read_dir(root).ok()?.flatten().collect();
    versions.sort_by_key(std::fs::DirEntry::file_name);
    versions
        .into_iter()
        .map(|e| e.path())
        .find(|p| p.join("reports/blocks.json").exists())
}

pub fn codec(dir: &std::path::Path) -> ChunkCodec {
    let report = std::fs::read_to_string(dir.join("reports/blocks.json")).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(dir.join("data/minecraft/worldgen/biome"))
        .unwrap()
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".json")
                .map(|n| format!("minecraft:{n}"))
        })
        .collect();
    names.sort();
    let info: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("version.json")).unwrap()).unwrap();
    ChunkCodec {
        registries: Registries {
            blocks: BlockRegistry::from_report(&report).unwrap(),
            biomes: BiomeRegistry::new(names),
        },
        dimension: Dimension::OVERWORLD,
        data_version: i32::try_from(info["world_version"].as_i64().unwrap()).unwrap(),
    }
}

/// Whether the state `block` of the generator is the vanilla state `id`: the same block, and
/// the same value for every property that the generator names (it leaves defaults out).
pub fn same(codec: &ChunkCodec, id: u32, block: &str) -> bool {
    let blocks = &codec.registries.blocks;
    let (name, props) = block
        .split_once('[')
        .map_or((block, ""), |(n, p)| (n, p.trim_end_matches(']')));
    if blocks.block_name(id) != Some(name) {
        return false;
    }
    let state = blocks.state(id).unwrap();
    props.split(',').filter(|p| !p.is_empty()).all(|p| {
        let (k, v) = p.split_once('=').unwrap();
        state.pairs().any(|(sk, sv)| sk == k && sv == v)
    })
}
