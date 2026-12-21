//! Reads the chunks that the vanilla server wrote (`cargo xtask reference-chunks`)
//! into the chunk model and back. Without a recording the test says so and passes:
//! recording needs Java 25 and takes minutes.
#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use std::path::{Path, PathBuf};

use loam_anvil::{ChunkCodec, Registries, WorldFolder};
use loam_world::{BiomeRegistry, BlockRegistry, Chunk, Dimension};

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

#[test]
fn every_vanilla_reference_chunk_survives_the_model() {
    let Some(dir) = version() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let Ok(sets) = std::fs::read_dir(dir.join("reference")) else {
        eprintln!(
            "skipped: no reference chunks (run `cargo xtask reference-chunks --accept-eula --quick`)"
        );
        return;
    };
    let codec = codec(&dir);
    let mut checked = 0;
    for set in sets.flatten() {
        for seed in std::fs::read_dir(set.path()).unwrap().flatten() {
            let mut regions = WorldFolder::new(seed.path())
                .dimension("minecraft:overworld", false)
                .unwrap();
            for (x, z) in regions.chunks().unwrap() {
                let nbt = regions.read_nbt(x, z).unwrap().unwrap();
                if nbt.get("status").and_then(|s| s.as_str()) != Some("minecraft:full") {
                    continue;
                }
                let chunk = codec.decode(&nbt).unwrap();
                let again = codec.decode(&codec.encode(&chunk).unwrap()).unwrap();
                assert_eq!(contents(&chunk), contents(&again), "chunk ({x}, {z})");
                assert_eq!(chunk.heightmaps, again.heightmaps, "chunk ({x}, {z})");
                assert_eq!(chunk.light, again.light, "chunk ({x}, {z})");
                assert_eq!(
                    chunk.block_entities, again.block_entities,
                    "chunk ({x}, {z})"
                );
                checked += 1;
            }
        }
    }
    eprintln!("{checked} vanilla chunks read, written and read again");
}
