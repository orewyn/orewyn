//! `example:flat`: a flat world generator as a WebAssembly foundation.
//!
//! It is the smallest real implementation of `loam:world-gen/api`: one step that takes an empty
//! chunk to `features`, filling it with bedrock at the bottom of the dimension and 126 blocks of stone above it (up to y 62 in
//! the overworld). The chunk
//! arrives and leaves as bytes in the formats of the `loam-world` crate.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use loam::world::host::blocks::read;
use loam::world::host::types::handles::WorldHandle;
use loam::chunks::codec::{decode_chunk, encode_chunk, encode_spawn};
use loam::chunks::{HeightmapKind, Status, StatusPlan};

/// The blocks of ground above the bedrock at the bottom of the world.
const GROUND: i32 = 126;
/// The heightmap value of that ground: blocks above the world's bottom, plus one.
const HEIGHT: u16 = 127;
/// The top of the ground in the overworld, whose lowest block is -64.
const OVERWORLD_TOP: i32 = 62;

#[loam::plugin]
struct Flat;

#[loam::handlers]
impl Flat {}

fn state(name: &str) -> Result<u32, String> {
    read::state_id(name)
}

#[loam::provides("loam:world-gen/api@0.1")]
impl Flat {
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
        let (bedrock, stone) = (state("minecraft:bedrock")?, state("minecraft:stone")?);
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let bottom = chunk.dimension.min_y;
        for y in bottom..=bottom + GROUND {
            let block = if y == bottom { bedrock } else { stone };
            for z in 0..16 {
                for x in 0..16 {
                    chunk.set_block(x0 + x, y, z0 + z, block);
                }
            }
        }
        for kind in [
            HeightmapKind::WorldSurface,
            HeightmapKind::OceanFloor,
            HeightmapKind::MotionBlocking,
            HeightmapKind::MotionBlockingNoLeaves,
        ] {
            chunk.heightmaps.set_map(kind, [HEIGHT; 256]);
        }
        chunk.status = status;
        Ok(encode_chunk(&chunk))
    }

    fn dimension_types(&mut self, _world: WorldHandle) -> Result<String, String> {
        Ok("minecraft:overworld\nminecraft:the_nether\nminecraft:the_end".to_string())
    }

    fn spawn(&mut self, _world: WorldHandle, _seed: i64) -> Result<Vec<u8>, String> {
        // ponytail: the spawn point of an overworld; another dimension sets `spawn`.
        Ok(encode_spawn(Some((0, OVERWORLD_TOP + 1, 0))))
    }
}
