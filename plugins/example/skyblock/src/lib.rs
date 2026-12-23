//! `example:skyblock`: the starting islands of the SkyBlock 2.1 map, as a world generator.
//!
//! Every chunk is void apart from the islands of [`islands`]. In a dimension with sky light
//! (the overworld) they are the L-shaped island and the sand island; without it (the Nether) the
//! island with the portal. The plugin holds only the layout, not the map's files.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod chest;
mod islands;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::chunks::codec::{decode_chunk, encode_chunk, encode_spawn};
use orewyn::chunks::{BlockEntity, BlockPos, Chunk, HeightmapKind, Status, StatusPlan};
use orewyn::world::host::blocks::read;
use orewyn::world::host::types::handles::WorldHandle;

use islands::{Block, Island, NETHER, OVERWORLD, SPAWN};

#[orewyn::plugin]
struct Skyblock;

#[orewyn::handlers]
impl Skyblock {}

#[orewyn::provides("orewyn:world-gen/api@0.1")]
impl Skyblock {
    fn statuses(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
        Ok(StatusPlan::single(Status::Features).encode())
    }

    fn generate(
        &mut self,
        _world: WorldHandle,
        _seed: i64,
        chunk: Vec<u8>,
        status: u8,
        _neighbours: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let status = Status::from_u8(status).ok_or("unknown status")?;
        let mut chunk = decode_chunk(&chunk).map_err(|e| e.to_string())?;
        let islands: &[Island] = if chunk.dimension.sky_light {
            &OVERWORLD
        } else {
            &NETHER
        };
        let mut heights = Heights::default();
        for island in islands {
            build(&mut chunk, island, &mut heights)?;
        }
        heights.set(&mut chunk);
        chunk.status = status;
        Ok(encode_chunk(&chunk))
    }

    fn dimension_types(&mut self, _world: WorldHandle) -> Result<String, String> {
        // The End has no sky light either, so it would get the Nether island: not offered.
        Ok("minecraft:overworld\nminecraft:the_nether".to_string())
    }

    fn spawn(&mut self, _world: WorldHandle, _seed: i64) -> Result<Vec<u8>, String> {
        Ok(encode_spawn(Some(SPAWN)))
    }
}

/// Puts the blocks of an island that lie in this chunk into it.
fn build(chunk: &mut Chunk, island: &Island, heights: &mut Heights) -> Result<(), String> {
    for (x, y, z, block) in island.blocks() {
        if (x >> 4, z >> 4) != (chunk.pos.x, chunk.pos.z) {
            continue;
        }
        let state = read::state_id(&block.state(island.leaf_distance(x, y, z)))?;
        chunk.set_block(x, y, z, state);
        heights.add(x, y - chunk.dimension.min_y, z, block);
        if let Block::Chest(items) = block {
            let pos = BlockPos { x, y, z };
            let nbt = chest::nbt(items);
            chunk.block_entities.insert(pos, BlockEntity { pos, nbt });
        }
    }
    Ok(())
}

/// The four heightmaps that the client reads: for each column, the top block that counts,
/// as blocks above the world's bottom plus one.
struct Heights([(HeightmapKind, [u16; 256]); 4]);

impl Default for Heights {
    fn default() -> Self {
        Self(
            [
                HeightmapKind::WorldSurface,
                HeightmapKind::OceanFloor,
                HeightmapKind::MotionBlocking,
                HeightmapKind::MotionBlockingNoLeaves,
            ]
            .map(|kind| (kind, [0; 256])),
        )
    }
}

impl Heights {
    fn add(&mut self, x: i32, above_bottom: i32, z: i32, block: Block) {
        let column = usize::try_from((z & 15) * 16 + (x & 15)).unwrap_or(0);
        let height = u16::try_from(above_bottom + 1).unwrap_or(0);
        for (kind, map) in &mut self.0 {
            let counts = match kind {
                HeightmapKind::WorldSurface => true,
                HeightmapKind::MotionBlockingNoLeaves => {
                    block.blocks_motion() && !block.is_leaves()
                }
                _ => block.blocks_motion(),
            };
            if let Some(top) = map.get_mut(column).filter(|_| counts) {
                *top = (*top).max(height);
            }
        }
    }

    fn set(self, chunk: &mut Chunk) {
        for (kind, map) in self.0 {
            chunk.heightmaps.set_map(kind, map);
        }
    }
}
