//! `test:flat`: a flat world generator as a WebAssembly plugin.
//!
//! It is the smallest real implementation of `orewyn:world-gen/api`: one step that takes an empty
//! chunk to `features`, filling it with bedrock at the bottom of the dimension and 126 blocks of stone above it (up to y 62 in
//! the overworld). The chunk
//! arrives and leaves as bytes in the formats of the `orewyn_shared::world` module.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::Error;
use orewyn::cache;
use orewyn::chunks::codec::{decode_chunk, encode_chunk, encode_spawn};
use orewyn::chunks::{BlockPos, HeightmapKind, PalettedContainer, Status, StatusPlan};
use orewyn::world::host::blocks::read;
use orewyn::world::host::types::handles::WorldHandle;

/// The blocks of ground above the bedrock at the bottom of the world.
const GROUND: i32 = 126;
/// The heightmap value of that ground: blocks above the world's bottom, plus one.
const HEIGHT: u16 = 127;
/// The sections above the bottom one that are stone all through.
const FULL_SECTIONS: usize = (GROUND as usize + 1) / 16 - 1;
/// The top of the ground in the overworld, whose lowest block is -64.
const OVERWORLD_TOP: i32 = 62;

#[orewyn::plugin]
struct Flat;

#[orewyn::handlers]
impl Flat {}

fn state(name: &str) -> Result<u32, String> {
    read::state_id(name)
}

#[orewyn::provides("orewyn:world-gen/api@0.2")]
impl Flat {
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
        let (bedrock, stone) = (state("minecraft:bedrock")?, state("minecraft:stone")?);
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let bottom = chunk.dimension.min_y;
        // What the copies share: one of them makes it, and the others read it. The claim of
        // `left` is never put, so it ends with the call.
        let layers = cache::get_or_make(b"layers", || Ok::<_, Error>(alloc::vec![GROUND as u8]))
            .map_err(|e| e.to_string())?;
        cache::claim(b"left").map_err(|e| e.to_string())?;
        let ground = i32::from(*layers.first().ok_or("no layers")?);
        // Sections of nothing but stone are filled at once. Setting their blocks one by one
        // costs a large part of the hard deadline, and a busy machine then traps the call.
        let strategy = chunk.formats.blocks;
        for section in chunk.sections.iter_mut().skip(1).take(FULL_SECTIONS) {
            section.blocks = PalettedContainer::filled(strategy, stone);
        }
        // The bottom section holds the bedrock, and the top one ends below its last layer.
        let top = bottom + ground;
        for y in (bottom..bottom + 16).chain(top - top.rem_euclid(16)..=top) {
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

    fn dimension_types(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<String, String> {
        Ok("minecraft:overworld\nminecraft:the_nether\nminecraft:the_end".to_string())
    }

    fn spawn(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
        // ponytail: the spawn point of an overworld; another dimension sets `spawn`.
        Ok(encode_spawn(Some(BlockPos::new(0, OVERWORLD_TOP + 1, 0))))
    }
}
