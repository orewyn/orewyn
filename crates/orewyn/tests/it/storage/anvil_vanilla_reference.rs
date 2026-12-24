//! Reads the chunks that the vanilla server wrote (`cargo xtask reference-chunks`)
//! of the overworld and the Nether into the chunk model and back. Without a recording the test says so and passes:
//! recording needs Java 25 and takes minutes.
#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use crate::storage::common::recordings;

use std::path::{Path, PathBuf};

use orewyn::storage::anvil::{ChunkCodec, Registries, WorldFolder};
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Chunk, Dimension};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla")
}

fn version() -> Option<PathBuf> {
    let mut versions: Vec<_> = std::fs::read_dir(root()).ok()?.flatten().collect();
    versions.sort_by_key(std::fs::DirEntry::file_name);
    versions
        .into_iter()
        .map(|e| e.path())
        .find(|p| p.join("reports/blocks.json").exists())
}

fn codec(dir: &Path) -> ChunkCodec {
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

fn contents(c: &Chunk) -> Vec<Vec<u32>> {
    c.sections
        .iter()
        .map(|s| {
            (0..4096)
                .map(|i| s.blocks.get(i))
                .chain((0..64).map(|i| s.biomes.get(i)))
                .collect()
        })
        .collect()
}

/// The dimensions with recordings under `reference/`, each with its folder and height.
const DIMENSIONS: [(&str, &str, Dimension); 3] = [
    ("", "minecraft:overworld", Dimension::OVERWORLD),
    ("the_nether", "minecraft:the_nether", Dimension::NETHER),
    ("the_end", "minecraft:the_end", Dimension::END),
];

/// The chunks read of each recording. A full recording holds 50,000, which in a debug build
/// is past the ten minutes a test may take; `OREWYN_PARITY_ALL=1` reads them all.
const SAMPLE: usize = 256;

/// The seed folders of the `terrain` and `features` sets under `dir`.
fn recordings(dir: &Path) -> Vec<PathBuf> {
    ["terrain", "features"]
        .iter()
        .filter_map(|set| std::fs::read_dir(dir.join(set)).ok())
        .flat_map(|seeds| seeds.flatten().map(|s| s.path()))
        .collect()
}

/// Reads up to `limit` chunks of any status of one recording, writes each and reads it again.
fn survive(codec: &ChunkCodec, seed: &Path, id: &str, limit: usize) -> usize {
    let mut regions = WorldFolder::new(seed).dimension(id, false).unwrap();
    let mut checked = 0;
    for (x, z) in regions.chunks().unwrap() {
        if checked >= limit {
            break;
        }
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        let chunk = codec.decode(&nbt).unwrap();
        let again = codec.decode(&codec.encode(&chunk).unwrap()).unwrap();
        assert_eq!(chunk.status, again.status, "{id} chunk ({x}, {z})");
        assert_eq!(contents(&chunk), contents(&again), "{id} chunk ({x}, {z})");
        assert_eq!(chunk.heightmaps, again.heightmaps, "{id} chunk ({x}, {z})");
        assert_eq!(chunk.light, again.light, "{id} chunk ({x}, {z})");
        assert_eq!(
            chunk.block_entities, again.block_entities,
            "{id} chunk ({x}, {z})"
        );
        checked += 1;
    }
    checked
}

#[test]
fn every_vanilla_reference_chunk_survives_the_model() {
    let Some(dir) = version() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let limit = if std::env::var_os("OREWYN_PARITY_ALL").is_some() {
        usize::MAX
    } else {
        SAMPLE
    };
    for (folder, id, dimension) in DIMENSIONS {
        let seeds = recordings(&dir.join("reference").join(folder));
        if seeds.is_empty() {
            recordings::skip(&format!(
                "no {id} reference chunks (run `cargo xtask reference-chunks --accept-eula --quick`)"
            ));
            continue;
        }
        let codec = ChunkCodec {
            dimension,
            ..codec(&dir)
        };
        let checked: usize = seeds.iter().map(|s| survive(&codec, s, id, limit)).sum();
        assert!(checked > 0, "no {id} chunk in {seeds:?}");
        eprintln!("{checked} vanilla {id} chunks read, written and read again");
    }
}
