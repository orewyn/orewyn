//! The conversion against a block-by-block reference: the same chunk sections and heightmaps.

use std::sync::Arc;

use loam_world::{BiomeRegistry, BlockRegistry, Chunk, Dimension, HeightmapKind};

use super::super::{convert, heights};
use super::{empty_in, setup_stem};
use crate::biome::ChunkBiomes;
use crate::stem::Stem;
use crate::terrain::ChunkBuffer;

fn state_id(blocks: &BlockRegistry, text: &str) -> u32 {
    let (name, props) = text
        .split_once('[')
        .map_or((text, ""), |(n, p)| (n, p.trim_end_matches(']')));
    let default = blocks.state_id(name, &[]).unwrap();
    let mut wanted: Vec<(&str, &str)> =
        props.split(',').filter_map(|p| p.split_once('=')).collect();
    if wanted.is_empty() {
        return default;
    }
    for (k, v) in &blocks.state(default).unwrap().properties {
        if !wanted.iter().any(|(wk, _)| wk == k) {
            wanted.push((k, v));
        }
    }
    blocks.state_id(name, &wanted).unwrap()
}

/// One `set_block` and one `set_biome` for each block, as the conversion first was.
fn fill_each(
    chunk: &mut Chunk,
    buffer: &ChunkBuffer,
    biomes: &ChunkBiomes,
    blocks: &BlockRegistry,
    registry: &BiomeRegistry,
) {
    let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
    let air = blocks.state_id("minecraft:air", &[]).unwrap();
    for y in buffer.min_y()..=buffer.max_y() {
        for z in 0..16 {
            for x in 0..16 {
                let (bx, bz) = (x0 + x, z0 + z);
                let id = state_id(blocks, buffer.get(bx, y, bz).as_str());
                if id != air {
                    chunk.set_block(bx, y, bz, id);
                }
            }
        }
    }
    // Biomes cover the whole dimension, which can be higher than the noise (the Nether).
    let extent = chunk.dimension;
    for y in extent.min_y..extent.min_y + extent.height {
        for z in 0..16 {
            for x in 0..16 {
                let (bx, bz) = (x0 + x, z0 + z);
                let biome = registry.id(&biomes.biome(bx, y, bz)).unwrap();
                chunk.set_biome(bx, y, bz, biome);
            }
        }
    }
}

/// The heightmaps by block names, a block at a time from the top.
fn heights_each(chunk: &Chunk, blocks: &BlockRegistry) -> ([u16; 256], [u16; 256]) {
    let min_y = chunk.dimension.min_y;
    let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
    let (mut surface, mut floor) = ([0_u16; 256], [0_u16; 256]);
    for z in 0..16 {
        for x in 0..16 {
            let i = (z * 16 + x) as usize;
            for y in (min_y..min_y + chunk.dimension.height).rev() {
                let id = chunk.block(x0 + x, y, z0 + z).unwrap();
                let name = blocks.block_name(id).unwrap();
                let air = matches!(
                    name,
                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                );
                let fluid = matches!(
                    name,
                    "minecraft:water" | "minecraft:lava" | "minecraft:bubble_column"
                );
                let height = u16::try_from(y + 1 - min_y).unwrap();
                if surface[i] == 0 && !air {
                    surface[i] = height;
                }
                if !air && !fluid {
                    floor[i] = height;
                    break;
                }
            }
        }
    }
    (surface, floor)
}

/// Compares the two conversions of some chunks of `stem`; `base` is the state that the
/// corners of every chunk section hold before, so that a chunk is not always empty.
fn compare(stem: Stem, dimension: Dimension, chunks: &[(i32, i32, u32)]) {
    let Some((g, blocks, registry)) = setup_stem(stem) else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    for &(cx, cz, base) in chunks {
        let (buffer, biomes) = g
            .with_terrain(1, |t| t.generate_with_biomes(cx, cz))
            .unwrap()
            .unwrap();
        let biomes: Arc<ChunkBiomes> = biomes;
        let mut want = empty_in(dimension, &blocks, &registry, cx, cz);
        let mut got = empty_in(dimension, &blocks, &registry, cx, cz);
        for chunk in [&mut want, &mut got] {
            for section in &mut chunk.sections {
                section.blocks.set(0, base);
                section.blocks.set(4095, base);
            }
            chunk.sections[3].blocks.set(77, base);
        }
        fill_each(&mut want, &buffer, &biomes, &blocks, &registry);
        convert::fill(&mut got, &buffer, &biomes, &blocks, &registry).unwrap();
        assert_eq!(got.sections, want.sections, "chunk {cx} {cz}");
        heights::heightmaps(&mut got, &blocks);
        let (surface, floor) = heights_each(&want, &blocks);
        let map = |kind| got.heightmaps.map(kind);
        assert_eq!(map(HeightmapKind::WorldSurface), Some(&surface));
        assert_eq!(map(HeightmapKind::MotionBlocking), Some(&surface));
        assert_eq!(map(HeightmapKind::OceanFloor), Some(&floor));
        assert_eq!(map(HeightmapKind::OceanFloorWg), Some(&floor));
    }
}

/// A block state that is not air, to fill a chunk with before the conversion.
const BASE: u32 = 1;

#[test]
fn a_section_at_a_time_gives_the_chunk_of_a_block_at_a_time() {
    // Land, ocean, a biome border, far from the origin; and a chunk that was not empty,
    // where air keeps what was there.
    compare(
        Stem::OVERWORLD,
        Dimension::OVERWORLD,
        &[
            (3, -2, 0),
            (0, 0, 0),
            (40, 17, 0),
            (-700, 900, 0),
            (5, 5, BASE),
        ],
    );
}

#[test]
fn the_nether_has_biomes_above_its_noise() {
    compare(
        Stem::NETHER,
        Dimension::NETHER,
        &[(0, 0, 0), (-9, 31, 0), (12, 4, BASE)],
    );
}

#[test]
fn the_end_converts_as_a_block_at_a_time_does() {
    // The main island, the void around it and the outer islands.
    compare(
        Stem::END,
        Dimension::END,
        &[(0, 0, 0), (30, 0, 0), (80, -75, BASE)],
    );
}

#[test]
fn states_written_a_section_at_a_time_are_those_written_a_block_at_a_time() {
    use loam_world::{ChunkPos, Formats, Strategy};
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    // A state for each block from a hash of its position: runs of air, a few states low
    // down and many different ones in one chunk section, which moves it to global IDs.
    let state = |x: i32, y: i32, z: i32| {
        let h = (x.wrapping_mul(31) ^ y.wrapping_mul(17) ^ z.wrapping_mul(7)).rem_euclid(1000);
        match y {
            100.. => 0,
            64..100 => u32::try_from(h).unwrap(),
            _ => u32::try_from(h % 5).unwrap(),
        }
    };
    let pos = ChunkPos { x: -4, z: 9 };
    let mut want = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
    let mut got = want.clone();
    for chunk in [&mut want, &mut got] {
        // Blocks that were there before: air keeps them.
        chunk.set_block(-64, 200, 144, 77);
        chunk.set_block(-60, -10, 150, 78);
    }
    for y in -64..320 {
        for z in 144..160 {
            for x in -64..-48 {
                if state(x, y, z) != 0 {
                    want.set_block(x, y, z, state(x, y, z));
                }
            }
        }
    }
    convert::states_into(&mut got, -64..=319, 0, |x, y, z| Ok(state(x, y, z))).unwrap();
    assert_eq!(got.sections, want.sections);
}
