//! The conversion against a block-by-block reference: the same chunk sections and heightmaps.

use std::sync::Arc;

use loam_world::{BiomeRegistry, BlockRegistry, Chunk, HeightmapKind};

use super::super::{convert, heights};
use super::{empty, setup};
use crate::biome::ChunkBiomes;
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

#[test]
fn a_section_at_a_time_gives_the_chunk_of_a_block_at_a_time() {
    let Some((g, blocks, registry)) = setup() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let stone = blocks.state_id("minecraft:stone", &[]).unwrap();
    // Land, ocean, a biome border, far from the origin; and a chunk that was not empty,
    // where air keeps what was there.
    for (cx, cz, base) in [
        (3, -2, 0),
        (0, 0, 0),
        (40, 17, 0),
        (-700, 900, 0),
        (5, 5, stone),
    ] {
        let (buffer, biomes) = g
            .with_terrain(1, |t| t.generate_with_biomes(cx, cz))
            .unwrap()
            .unwrap();
        let biomes: Arc<ChunkBiomes> = biomes;
        let mut want = empty(&blocks, &registry, cx, cz);
        let mut got = empty(&blocks, &registry, cx, cz);
        for chunk in [&mut want, &mut got] {
            for section in &mut chunk.sections {
                section.blocks.set(0, base);
                section.blocks.set(4095, base);
            }
            chunk.sections[3].blocks.set(77, stone);
        }
        fill_each(&mut want, &buffer, &biomes, &blocks, &registry);
        convert::fill(&mut got, &buffer, &biomes, &blocks, &registry).unwrap();
        assert_eq!(got.sections, want.sections, "chunk {cx} {cz}");
        heights::heightmaps(&mut got, &blocks);
        let (surface, floor) = heights_each(&want, &blocks);
        assert_eq!(
            got.heightmaps.map(HeightmapKind::WorldSurface),
            Some(&surface)
        );
        assert_eq!(
            got.heightmaps.map(HeightmapKind::MotionBlocking),
            Some(&surface)
        );
        assert_eq!(got.heightmaps.map(HeightmapKind::OceanFloor), Some(&floor));
        assert_eq!(
            got.heightmaps.map(HeightmapKind::OceanFloorWg),
            Some(&floor)
        );
    }
}
