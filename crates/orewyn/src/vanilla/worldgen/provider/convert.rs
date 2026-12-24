//! From the generator's blocks and biome names to the chunk model's IDs, a whole chunk
//! section at a time.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use orewyn_shared::world::{
    BiomeRegistry, BlockEntity, BlockPos, BlockRegistry, CartKind, Chunk, Compound, HeightmapKind,
    PaletteKind, SavedCart, Tag,
};

use super::EncodeBlockEntity;
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::features::ChunkData;
use crate::vanilla::worldgen::features::Heightmap;
use crate::vanilla::worldgen::terrain::{Block, ChunkBuffer};

/// The chunk model's heightmaps and the vanilla predicate of each.
pub(super) const MAPS: [(HeightmapKind, Heightmap); 6] = [
    (HeightmapKind::WorldSurfaceWg, Heightmap::WorldSurfaceWg),
    (HeightmapKind::WorldSurface, Heightmap::WorldSurface),
    (HeightmapKind::OceanFloorWg, Heightmap::OceanFloorWg),
    (HeightmapKind::OceanFloor, Heightmap::OceanFloor),
    (HeightmapKind::MotionBlocking, Heightmap::MotionBlocking),
    (
        HeightmapKind::MotionBlockingNoLeaves,
        Heightmap::MotionBlockingNoLeaves,
    ),
];

/// Marks a noise biome that the registry does not know; an error only when a block has it.
const UNKNOWN: u32 = u32::MAX;

fn state_id(blocks: &BlockRegistry, text: &str) -> Option<u32> {
    let (name, props) = text
        .split_once('[')
        .map_or((text, ""), |(n, p)| (n, p.trim_end_matches(']')));
    let wanted: Vec<(&str, &str)> = props.split(',').filter_map(|p| p.split_once('=')).collect();
    blocks.state_id_or_default(name, &wanted)
}

/// The registry IDs of the generator's blocks: a chunk has few different ones, in long runs.
struct States<'a> {
    blocks: &'a BlockRegistry,
    known: Vec<(Block, u32)>,
}

impl States<'_> {
    fn id(&mut self, block: Block) -> Result<u32, String> {
        if let Some((_, id)) = self.known.iter().find(|(b, _)| *b == block) {
            return Ok(*id);
        }
        let id = state_id(self.blocks, block.as_str())
            .ok_or_else(|| format!("unknown block state {}", block.as_str()))?;
        self.known.push((block, id));
        Ok(id)
    }
}

/// The registry ID of each noise biome around the chunk, [`UNKNOWN`] for a name that the
/// registry does not have.
fn biome_ids(biomes: &ChunkBiomes, registry: &BiomeRegistry) -> Vec<u32> {
    let mut known: Vec<(&Arc<str>, u32)> = Vec::new();
    let mut last: Option<(&Arc<str>, u32)> = None;
    biomes
        .noise_biomes()
        .iter()
        .map(|name| {
            if let Some((_, id)) = last.filter(|(n, _)| Arc::ptr_eq(n, name)) {
                return id;
            }
            let found = known
                .iter()
                .find(|(n, _)| ***n == **name)
                .map(|(_, id)| *id);
            let id = found.unwrap_or_else(|| {
                let id = registry.id(name).unwrap_or(UNKNOWN);
                known.push((name, id));
                id
            });
            last = Some((name, id));
            id
        })
        .collect()
}

/// Writes the block entities of a decorated chunk into `chunk`.
pub(super) fn block_entities(chunk: &mut Chunk, data: &ChunkData, encode: EncodeBlockEntity) {
    chunk.block_entities = data
        .block_entities()
        .map(|([x, y, z], data)| {
            let pos = BlockPos { x, y, z };
            let nbt = encode(data);
            (pos, BlockEntity { pos, nbt })
        })
        .collect();
}

/// Writes the chest minecarts that structures placed into `chunk`, each where vanilla spawns
/// it: at the middle of the block of its rail.
pub(super) fn chest_carts(chunk: &mut Chunk, data: &ChunkData, encode: EncodeBlockEntity) {
    let carts: Vec<SavedCart> = data
        .chest_carts()
        .iter()
        .map(|cart| {
            let loot = Compound::from([
                ("LootTable".into(), Tag::String(cart.loot_table.into())),
                ("LootTableSeed".into(), Tag::Long(cart.seed)),
            ]);
            SavedCart {
                kind: CartKind::Chest,
                position: cart.at.map(|v| f64::from(v) + 0.5),
                motion: [0.0; 3],
                rotation: [0.0; 2],
                flipped: false,
                nbt: encode(&loot),
            }
        })
        .collect();
    chunk.minecarts = (!carts.is_empty()).then_some(carts);
}

/// Writes the blocks and the block biomes of `buffer` into `chunk`. Air leaves the block
/// that the chunk had, and a chunk section outside the heights of `buffer` keeps its blocks.
pub(super) fn fill(
    chunk: &mut Chunk,
    buffer: &ChunkBuffer,
    biomes: &ChunkBiomes,
    blocks: &BlockRegistry,
    registry: &BiomeRegistry,
) -> Result<(), String> {
    let air = blocks.state_id("minecraft:air", &[]).ok_or("no air")?;
    let mut states = States {
        blocks,
        known: vec![(Block::air(), air)],
    };
    let mut last = (Block::air(), air);
    let heights = buffer.min_y()..=buffer.max_y();
    states_into(chunk, heights, air, |x, y, z| {
        let block = buffer.get(x, y, z);
        if block != last.0 {
            last = (block, states.id(block)?);
        }
        Ok(last.1)
    })?;
    self::biomes(chunk, biomes, registry)
}

/// Writes the state that `state` gives for each block of the chunk sections that lie whole
/// inside `heights`, a chunk section at a time. `air` leaves the block that the chunk had.
pub(super) fn states_into(
    chunk: &mut Chunk,
    heights: std::ops::RangeInclusive<i32>,
    air: u32,
    mut state: impl FnMut(i32, i32, i32) -> Result<u32, String>,
) -> Result<(), String> {
    let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
    let mut ids = vec![0_u32; 4096];
    let mut section_y = chunk.dimension.min_y;
    for section in &mut chunk.sections {
        let y0 = section_y;
        section_y += 16;
        if y0 < *heights.start() || y0 + 15 > *heights.end() {
            continue;
        }
        let single = section.blocks.kind() == PaletteKind::Single;
        let kept = single.then(|| section.blocks.get(0));
        for (i, slot) in (0_i32..).zip(&mut ids) {
            let id = state(x0 + (i & 15), y0 + (i >> 8), z0 + ((i >> 4) & 15))?;
            *slot = match (id == air, kept) {
                (false, _) => id,
                (true, Some(kept)) => kept,
                (true, None) => section.blocks.get(java::index(i)),
            };
        }
        section.blocks.set_all(&ids);
    }
    Ok(())
}

/// Writes the block biomes of a generated chunk into `chunk`. They cover the whole dimension,
/// which can be higher than the noise (the Nether).
pub(super) fn biomes(
    chunk: &mut Chunk,
    biomes: &ChunkBiomes,
    registry: &BiomeRegistry,
) -> Result<(), String> {
    let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
    let noise_ids = biome_ids(biomes, registry);
    // Most chunks lie inside one biome: then no block needs the search for its nearest.
    let uniform = noise_ids
        .first()
        .copied()
        .filter(|first| noise_ids.iter().all(|id| id == first));
    let mut ids = vec![0_u32; 4096];
    let mut section_y = chunk.dimension.min_y;
    for section in &mut chunk.sections {
        let y0 = section_y;
        section_y += 16;
        match uniform {
            Some(biome) => ids.fill(biome),
            None if biomes.covers(y0) => biomes.fill_section(y0, &noise_ids, &mut ids),
            None => each_biome(biomes, registry, (x0, y0, z0), &mut ids),
        }
        if ids.contains(&UNKNOWN) {
            return Err(unknown_biome(biomes, registry));
        }
        section.biomes.set_all(&ids);
    }
    Ok(())
}

/// The biome of each block of a chunk section that the table of `biomes` does not cover
/// whole: a block at a time, with the height clamped as `ChunkBiomes::biome` does.
fn each_biome(
    biomes: &ChunkBiomes,
    registry: &BiomeRegistry,
    low: (i32, i32, i32),
    ids: &mut [u32],
) {
    for (i, slot) in (0_i32..).zip(ids) {
        let name = biomes.biome(low.0 + (i & 15), low.1 + (i >> 8), low.2 + ((i >> 4) & 15));
        *slot = registry.id(&name).unwrap_or(UNKNOWN);
    }
}

fn unknown_biome(biomes: &ChunkBiomes, registry: &BiomeRegistry) -> String {
    let name = biomes
        .noise_biomes()
        .iter()
        .find(|name| registry.id(name).is_none());
    format!("unknown biome {}", name.map_or("", |n| &**n))
}
