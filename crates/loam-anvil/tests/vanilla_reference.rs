//! Reads the chunks that the vanilla server wrote (`cargo xtask reference-chunks`)
//! into the chunk model and back. Without a recording the test says so and passes:
//! recording needs Java 25 and takes minutes.
#![allow(missing_docs, clippy::unwrap_used, reason = "a test file")]

use std::collections::BTreeMap;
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
    let mut codec = codec(&dir);
    let mut checked = 0;
    // Where the recorder puts each dimension below `reference/`.
    for (folder, name, extent) in [
        ("", "minecraft:overworld", Dimension::OVERWORLD),
        ("the_nether", "minecraft:the_nether", Dimension::NETHER),
        ("the_end", "minecraft:the_end", Dimension::END),
    ] {
        codec.dimension = extent;
        let seeds = ["terrain", "features"]
            .into_iter()
            .filter_map(|set| std::fs::read_dir(dir.join("reference").join(folder).join(set)).ok())
            .flat_map(Iterator::flatten);
        for seed in seeds {
            let mut regions = WorldFolder::new(seed.path())
                .dimension(name, false)
                .unwrap();
            // A debug build is slow at this, so a normal run takes a few chunks of each status.
            let mut taken = BTreeMap::new();
            for (x, z) in regions.chunks().unwrap() {
                let nbt = regions.read_nbt(x, z).unwrap().unwrap();
                let status = nbt.get("status").and_then(|s| s.as_str()).unwrap();
                let seen = taken.entry(status.to_owned()).or_insert(0);
                *seen += 1;
                if *seen > 16 && std::env::var_os("LOAM_PARITY_ALL").is_none() {
                    continue;
                }
                let chunk = codec.decode(&nbt).unwrap();
                let again = codec.decode(&codec.encode(&chunk).unwrap()).unwrap();
                assert_eq!(contents(&chunk), contents(&again), "{name} ({x}, {z})");
                assert_eq!(chunk.heightmaps, again.heightmaps, "{name} ({x}, {z})");
                assert_eq!(chunk.light, again.light, "{name} ({x}, {z})");
                assert_eq!(
                    chunk.block_entities, again.block_entities,
                    "{name} ({x}, {z})"
                );
                checked += 1;
            }
        }
    }
    if checked == 0 {
        eprintln!(
            "skipped: no reference chunks (run `cargo xtask reference-chunks --accept-eula --quick`)"
        );
    }
    eprintln!("{checked} vanilla chunks read, written and read again");
}
