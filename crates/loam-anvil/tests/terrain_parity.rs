//! The terrain parity check: the blocks of Loam's `noise` status against the reference
//! chunks that the vanilla server wrote with empty feature lists
//! (`cargo xtask reference-chunks --set terrain`). Without a recording the test says so and
//! passes. Chunks that depend on the load order are skipped and counted.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "a test file"
)]

use std::path::PathBuf;

use loam_anvil::{ChunkCodec, Registries, WorldFolder};
use loam_vanilla_gen::terrain::TerrainGenerator;
use loam_world::{BiomeRegistry, BlockRegistry, Dimension};

fn vanilla_dir() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let mut versions: Vec<_> = std::fs::read_dir(root).ok()?.flatten().collect();
    versions.sort_by_key(std::fs::DirEntry::file_name);
    versions
        .into_iter()
        .map(|e| e.path())
        .find(|p| p.join("reports/blocks.json").exists())
}

fn codec(dir: &std::path::Path) -> ChunkCodec {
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
fn same(codec: &ChunkCodec, id: u32, block: &str) -> bool {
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
        state.properties.iter().any(|(sk, sv)| sk == k && sv == v)
    })
}

#[test]
fn terrain_matches_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let terrain = dir.join("reference/terrain");
    let Ok(seeds) = std::fs::read_dir(&terrain) else {
        eprintln!(
            "skipped: no terrain reference (run `cargo xtask reference-chunks --accept-eula --set terrain`)"
        );
        return;
    };
    // A debug build takes minutes for every chunk, so `cargo test` compares the first targets
    // of each seed. `LOAM_PARITY_ALL=1` with `--release` compares them all.
    let limit = if std::env::var_os("LOAM_PARITY_ALL").is_some() {
        usize::MAX
    } else {
        6
    };
    let codec = codec(&dir);
    let (mut chunks, mut skipped, mut wrong_blocks, mut fluid_spread) = (0, 0, 0, 0);
    for seed_dir in seeds.flatten() {
        let manifest: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(seed_dir.path().join("manifest.json")).unwrap(),
        )
        .unwrap();
        let seed = manifest["seed"].as_i64().unwrap();
        let skip: Vec<(i64, i64)> = manifest["order_dependent"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
            .collect();
        let generator = TerrainGenerator::new(&dir, seed).unwrap();
        let mut regions = WorldFolder::new(seed_dir.path())
            .dimension("minecraft:overworld", false)
            .unwrap();
        for target in manifest["targets"].as_array().unwrap().iter().take(limit) {
            let (x, z) = (target[0].as_i64().unwrap(), target[1].as_i64().unwrap());
            if skip.contains(&(x, z)) {
                skipped += 1;
                continue;
            }
            let nbt = regions.read_nbt(x as i32, z as i32).unwrap().unwrap();
            let want = codec.decode(&nbt).unwrap();
            let got = generator.generate(x as i32, z as i32).unwrap();
            let mut diffs = Vec::new();
            for y in -64..320 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let (bx, bz) = (x as i32 * 16 + lx, z as i32 * 16 + lz);
                        let id = want.block(bx, y, bz).unwrap();
                        let mine = got.get(bx, y, bz);
                        if !same(&codec, id, mine.as_str()) {
                            diffs.push((
                                bx,
                                y,
                                bz,
                                mine.as_str().to_owned(),
                                codec.registries.blocks.block_name(id).unwrap().to_owned(),
                            ));
                        }
                    }
                }
            }
            // Vanilla ticks fluids when it promotes a chunk and for a while after, so a fluid
            // flows into air next to it. That is the fluid step, not terrain: an air block
            // that vanilla filled with the fluid of a neighbour (in the generator's output, or
            // a block that the same rule accepted) is not counted.
            let mut real = diffs;
            let mut spread: Vec<(i32, i32, i32, String, String)> = Vec::new();
            loop {
                let before = real.len();
                let (hit, rest): (Vec<_>, Vec<_>) = real.into_iter().partition(|d| {
                    (d.4 == "minecraft:water" || d.4 == "minecraft:lava")
                        && d.3 == "minecraft:air"
                        && [
                            (1, 0, 0),
                            (-1, 0, 0),
                            (0, 1, 0),
                            (0, -1, 0),
                            (0, 0, 1),
                            (0, 0, -1),
                        ]
                        .iter()
                        .any(|(dx, dy, dz)| {
                            let at = (d.0 + dx, d.1 + dy, d.2 + dz);
                            // A neighbour in another chunk cannot be checked: the fluid may
                            // have flowed in from there.
                            (at.0 >> 4, at.2 >> 4) != (x as i32, z as i32)
                                || got.get(at.0, at.1, at.2).as_str() == d.4
                                || spread.iter().any(|s| (s.0, s.1, s.2) == at && s.4 == d.4)
                        })
                });
                spread.extend(hit);
                real = rest;
                if real.len() == before {
                    break;
                }
            }
            fluid_spread += spread.len();
            if !real.is_empty() {
                eprintln!(
                    "seed {seed} chunk ({x}, {z}): {} blocks differ, first {:?}",
                    real.len(),
                    &real[..real.len().min(3)]
                );
            }
            let diffs = real;
            wrong_blocks += diffs.len();
            chunks += 1;
        }
    }
    eprintln!(
        "{chunks} chunks compared, {skipped} skipped for load order, {fluid_spread} blocks of fluid flow ignored, {wrong_blocks} blocks differ"
    );
    assert_eq!(wrong_blocks, 0);
}
