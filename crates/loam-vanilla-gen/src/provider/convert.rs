//! From the generator's text blocks and biome names to the chunk model's IDs, and the
//! heightmaps of the result.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_world::{BiomeRegistry, BlockRegistry, Chunk, HeightmapKind};

use crate::biome::ChunkBiomes;
use crate::terrain::ChunkBuffer;

/// The state ID of a text block such as `minecraft:deepslate[axis=y]`. Properties that the text
/// leaves out keep their default.
fn state_id(blocks: &BlockRegistry, text: &str) -> Option<u32> {
    let (name, props) = text
        .split_once('[')
        .map_or((text, ""), |(n, p)| (n, p.trim_end_matches(']')));
    let default = blocks.state_id(name, &[])?;
    let mut wanted: Vec<(&str, &str)> =
        props.split(',').filter_map(|p| p.split_once('=')).collect();
    if wanted.is_empty() {
        return Some(default);
    }
    let base = blocks.state(default)?;
    for (k, v) in &base.properties {
        if !wanted.iter().any(|(wk, _)| wk == k) {
            wanted.push((k, v));
        }
    }
    blocks.state_id(name, &wanted)
}

/// Writes the blocks and biomes of a generated chunk into `chunk`.
pub(super) fn fill(
    chunk: &mut Chunk,
    buffer: &ChunkBuffer,
    biomes: &ChunkBiomes,
    blocks: &BlockRegistry,
    registry: &BiomeRegistry,
) -> Result<(), String> {
    let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
    let mut cache: BTreeMap<String, u32> = BTreeMap::new();
    let air = blocks.state_id("minecraft:air", &[]).ok_or("no air")?;
    for y in buffer.min_y()..=buffer.max_y() {
        for z in 0..16 {
            for x in 0..16 {
                let (bx, bz) = (x0 + x, z0 + z);
                let block = buffer.get(bx, y, bz);
                let id = if let Some(id) = cache.get(block.as_str()) {
                    *id
                } else {
                    let id = state_id(blocks, block.as_str())
                        .ok_or_else(|| format!("unknown block state {}", block.as_str()))?;
                    cache.insert(block.as_str().to_owned(), id);
                    id
                };
                if id != air {
                    chunk.set_block(bx, y, bz, id);
                }
            }
        }
    }
    self::biomes(chunk, biomes, registry)
}

/// Writes the biomes of a generated chunk into `chunk`.
pub(super) fn biomes(
    chunk: &mut Chunk,
    biomes: &ChunkBiomes,
    registry: &BiomeRegistry,
) -> Result<(), String> {
    let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
    let mut ids: BTreeMap<Arc<str>, Option<u32>> = BTreeMap::new();
    // Biomes cover the whole dimension, which can be higher than the noise (the Nether).
    let extent = chunk.dimension;
    for y in extent.min_y..extent.min_y + extent.height {
        for z in 0..16 {
            for x in 0..16 {
                let (bx, bz) = (x0 + x, z0 + z);
                let name = biomes.biome(bx, y, bz);
                let found = if let Some(b) = ids.get(&name) {
                    *b
                } else {
                    let b = registry.id(&name);
                    ids.insert(Arc::clone(&name), b);
                    b
                };
                let biome = found.ok_or_else(|| format!("unknown biome {name}"))?;
                chunk.set_biome(bx, y, bz, biome);
            }
        }
    }
    Ok(())
}

fn is_fluid(name: &str) -> bool {
    matches!(
        name,
        "minecraft:water" | "minecraft:lava" | "minecraft:bubble_column"
    )
}

/// The heightmaps of a chunk, from the block names.
// ponytail: air is free; for the ocean floor and motion blocking, fluids are free and
// everything else blocks. That is right for terrain, where the only blocks are cubes and fluids.
// Upgrade path: collision and leaf data from the block report once features place plants.
pub(super) fn heightmaps(chunk: &mut Chunk, blocks: &BlockRegistry) {
    let min_y = chunk.dimension.min_y;
    let top = min_y + chunk.dimension.height - 1;
    let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
    let mut surface = [0_u16; 256];
    let mut floor = [0_u16; 256];
    for z in 0..16 {
        for x in 0..16 {
            let (mut s, mut f) = (None, None);
            for y in (min_y..=top).rev() {
                let name = chunk
                    .block(x0 + x, y, z0 + z)
                    .and_then(|id| blocks.block_name(id))
                    .unwrap_or("minecraft:air");
                if s.is_none() && !blocks_is_air(name) {
                    s = Some(y);
                }
                if f.is_none() && !blocks_is_air(name) && !is_fluid(name) {
                    f = Some(y);
                }
                if s.is_some() && f.is_some() {
                    break;
                }
            }
            let at = |v: Option<i32>| v.map_or(0, |y| u16::try_from(y + 1 - min_y).unwrap_or(0));
            let i = (z * 16 + x) as usize;
            surface[i] = at(s);
            floor[i] = at(f);
        }
    }
    for kind in [HeightmapKind::WorldSurfaceWg, HeightmapKind::WorldSurface] {
        chunk.heightmaps.set_map(kind, surface);
    }
    for kind in [HeightmapKind::OceanFloorWg, HeightmapKind::OceanFloor] {
        chunk.heightmaps.set_map(kind, floor);
    }
    // Motion blocking counts a fluid as blocking, so it follows the surface.
    for kind in [
        HeightmapKind::MotionBlocking,
        HeightmapKind::MotionBlockingNoLeaves,
    ] {
        chunk.heightmaps.set_map(kind, surface);
    }
}

fn blocks_is_air(name: &str) -> bool {
    matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}
