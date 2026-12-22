//! From the generator's text blocks and biome names to the chunk model's IDs.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_world::{BiomeRegistry, BlockRegistry, Chunk};

use crate::biome::ChunkBiomes;
use crate::terrain::ChunkBuffer;

/// The state ID of a text block such as `minecraft:deepslate[axis=y]`. Properties that the text
/// leaves out keep their default.
fn state_id(blocks: &BlockRegistry, text: &str) -> Option<u32> {
    let (name, props) = text
        .split_once('[')
        .map_or((text, ""), |(n, p)| (n, p.trim_end_matches(']')));
    let wanted: Vec<(&str, &str)> = props.split(',').filter_map(|p| p.split_once('=')).collect();
    blocks.state_id_or_default(name, &wanted)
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
