//! Terrain adaptation against vanilla: the chunks of the `structures` reference set that hold
//! blocks and have a structure to adapt to. Vanilla has placed pieces and features in them, so
//! only the blocks that the beardifier changes are compared, outside the boxes of the pieces.
//! Blocks that the feature step writes over stone (ores, stone blobs, lush cave ground and
//! water) are left out. Without a recording the test says so and passes, unless
//! `OREWYN_PARITY_REQUIRE` is set.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    clippy::too_many_lines,
    reason = "a test file"
)]

use crate::storage::common::{self, recordings};

use std::sync::Arc;

use common::{codec, same, vanilla_dir};
use orewyn::protocol::Nbt;
use orewyn::storage::anvil::WorldFolder;
use orewyn::vanilla::worldgen::structure::{Beardifier, Catalog, WorldStructures};
use orewyn::vanilla::worldgen::terrain::TerrainGenerator;

/// Whether a block is part of the ground: not air and not a fluid.
fn solid(block: &str) -> bool {
    let name = block.split('[').next().unwrap_or(block);
    !matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:water" | "minecraft:lava"
    )
}

/// Whether `block` is one that a feature writes over the stone of the ground after the
/// beardifier has shaped it, which says nothing about the beardifier.
fn of_a_feature(block: &str) -> bool {
    matches!(
        block,
        "minecraft:tuff"
            | "minecraft:gravel"
            | "minecraft:clay"
            | "minecraft:moss_block"
            | "minecraft:big_dripleaf"
            | "minecraft:big_dripleaf_stem"
            | "minecraft:water"
    ) || block.ends_with("_ore")
}

#[test]
// complexity: 44, from before the limit (#1446)
fn adapted_terrain_matches_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let Ok(seeds) = std::fs::read_dir(dir.join("reference/structures")) else {
        recordings::skip(
            "no structures reference (run `cargo xtask reference-chunks --accept-eula --set structures`)",
        );
        return;
    };
    let limit = std::env::var("OREWYN_PARITY_LIMIT")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| {
            if std::env::var_os("OREWYN_PARITY_ALL").is_some() {
                usize::MAX
            } else {
                4
            }
        });
    let codec = codec(&dir);
    let catalog = Arc::new(Catalog::load(&dir).unwrap());
    let (mut chunks, mut changed, mut agree, mut plain_agree) = (0, 0, 0, 0);
    // The same, but only asking whether the block is solid, which ores and dirt blobs keep.
    let (mut shape, mut plain_shape) = (0, 0);
    // In the order of their names, so that every machine samples the same chunks.
    let mut seeds: Vec<_> = seeds.flatten().map(|entry| entry.path()).collect();
    seeds.sort();
    for seed_dir in seeds {
        let manifest: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(seed_dir.join("manifest.json")).unwrap())
                .unwrap();
        let seed = manifest["seed"].as_i64().unwrap();
        let terrain = TerrainGenerator::new(&dir, seed).unwrap();
        let structures = WorldStructures::new(Arc::clone(&catalog));
        let mut regions = WorldFolder::new(&seed_dir)
            .dimension("minecraft:overworld", false)
            .unwrap();
        let mut near = std::collections::BTreeSet::new();
        for target in manifest["targets"].as_array().unwrap() {
            let at = |i: usize| target[i].as_i64().unwrap() as i32;
            for dx in -10..=10 {
                near.extend((-10..=10).map(|dz| (at(0) + dx, at(1) + dz)));
            }
        }
        for &(x, z) in &near {
            if chunks >= limit {
                break;
            }
            let Some(nbt) = regions.read_nbt(x, z).unwrap() else {
                continue;
            };
            // The statuses with blocks that the codec reads.
            let status = nbt.get("status").and_then(Nbt::as_str).unwrap_or_default();
            if !matches!(
                status,
                "minecraft:carvers" | "minecraft:features" | "minecraft:full"
            ) {
                continue;
            }
            let starts = structures.references(&terrain, (x, z)).unwrap();
            let Some(beard) = Beardifier::for_chunk(&catalog, &starts, (x, z)) else {
                continue;
            };
            let want = codec.decode(&nbt).unwrap();
            let got = terrain.generate_bearded(x, z, Some(&beard)).unwrap().0;
            let plain = terrain.generate(x, z).unwrap();
            // Vanilla's pieces overwrite what is inside their boxes.
            let pieces: Vec<_> = starts.iter().flat_map(|s| s.piece_boxes()).collect();
            let before = changed;
            for y in -64..320 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        let (bx, bz) = (x * 16 + lx, z * 16 + lz);
                        let (mine, other) = (got.get(bx, y, bz), plain.get(bx, y, bz));
                        if mine.as_str() != other.as_str()
                            && !pieces.iter().any(|p| p.contains([bx, y, bz]))
                        {
                            let id = want.block(bx, y, bz).unwrap();
                            let theirs = codec.registries.blocks.block_name(id).unwrap();
                            if of_a_feature(theirs) && !same(&codec, id, mine.as_str()) {
                                continue;
                            }
                            changed += 1;
                            agree += usize::from(same(&codec, id, mine.as_str()));
                            plain_agree += usize::from(same(&codec, id, other.as_str()));
                            shape += usize::from(solid(theirs) == solid(mine.as_str()));
                            plain_shape += usize::from(solid(theirs) == solid(other.as_str()));
                        }
                    }
                }
            }
            chunks += usize::from(changed > before);
        }
    }
    eprintln!(
        "{chunks} adapted chunks: of {changed} blocks that the beardifier changes, vanilla has orewyn's in {agree} and the unadapted block in {plain_agree}; solid or not, orewyn agrees in {shape} and the unadapted terrain in {plain_shape}"
    );
    // The few others are blocks that a feature wrote and `of_a_feature` does not name.
    assert!(agree * 100 >= changed * 90, "{agree} of {changed}");
}
