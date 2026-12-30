//! `test:islands`: a void world with one small island, for the tests of what a generator can put
//! into a chunk: blocks with properties, heightmaps and a block entity with data.
//!
//! A dimension with sky light gets a grass block and a chest; one without gets glowstone.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::chunks::codec::{decode_chunk, encode_chunk, encode_spawn};
use orewyn::chunks::{BlockEntity, BlockPos, Chunk, HeightmapKind, Status, StatusPlan};
use orewyn::world::host::blocks::read;
use orewyn::world::host::types::handles::WorldHandle;

/// The height of the island.
const Y: i32 = 63;

/// The NBT of a chest with three diamonds in its first slot, as an unnamed root compound.
const CHEST: &[u8] = b"\x0a\
\x08\x00\x02id\x00\x0fminecraft:chest\
\x09\x00\x05Items\x0a\x00\x00\x00\x01\
\x01\x00\x04Slot\x00\
\x08\x00\x02id\x00\x11minecraft:diamond\
\x03\x00\x05count\x00\x00\x00\x03\
\x00\x00";

#[orewyn::plugin]
struct Islands;

#[orewyn::handlers]
impl Islands {}

/// Puts `name` at `(x, y, z)` if this chunk holds it, and raises the heightmaps to it.
fn place(
    chunk: &mut Chunk,
    heights: &mut [u16; 256],
    name: &str,
    x: i32,
    y: i32,
) -> Result<(), String> {
    if (x >> 4, 0) != (chunk.pos.x, chunk.pos.z) {
        return Ok(());
    }
    chunk.set_block(x, y, 0, read::state_id(name)?);
    let column = usize::try_from(x & 15).map_err(|e| e.to_string())?;
    let height = u16::try_from(y - chunk.dimension.min_y + 1).map_err(|e| e.to_string())?;
    if let Some(top) = heights.get_mut(column) {
        *top = (*top).max(height);
    }
    Ok(())
}

#[orewyn::provides("orewyn:world-gen/api@0.2")]
impl Islands {
    fn statuses(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(StatusPlan::single(Status::Features).encode())
    }

    fn generate(
        &mut self,
        _world: WorldHandle,
        _about: Vec<u8>,
        chunk: Vec<u8>,
        status: u8,
        _neighbours: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let status = Status::from_u8(status).ok_or("unknown status")?;
        let mut chunk = decode_chunk(&chunk).map_err(|e| e.to_string())?;
        let mut heights = [0; 256];
        if chunk.dimension.sky_light {
            place(
                &mut chunk,
                &mut heights,
                "minecraft:grass_block[snowy=false]",
                0,
                Y,
            )?;
            let chest = "minecraft:chest[facing=east,type=single,waterlogged=false]";
            place(&mut chunk, &mut heights, chest, 1, Y)?;
            if (chunk.pos.x, chunk.pos.z) == (0, 0) {
                let pos = BlockPos { x: 1, y: Y, z: 0 };
                let nbt = CHEST.to_vec();
                chunk.block_entities.make_mut().insert(pos, BlockEntity { pos, nbt });
            }
        } else {
            place(&mut chunk, &mut heights, "minecraft:glowstone", 0, Y)?;
        }
        for kind in [
            HeightmapKind::WorldSurface,
            HeightmapKind::OceanFloor,
            HeightmapKind::MotionBlocking,
            HeightmapKind::MotionBlockingNoLeaves,
        ] {
            chunk.heightmaps.set_map(kind, heights);
        }
        chunk.status = status;
        Ok(encode_chunk(&chunk))
    }

    fn dimension_types(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<String, String> {
        Ok("minecraft:overworld\nminecraft:the_nether".to_string())
    }

    fn spawn(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(encode_spawn(Some(BlockPos::new(0, Y + 1, 0))))
    }
}
