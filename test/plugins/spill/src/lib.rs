//! `test:spill`: a void world whose `features` step puts glowstone into its chunk and the 8
//! around it, one block for each of them, and whose last step puts one more into the chunk
//! that it finishes.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::chunks::codec::{
    decode_chunk, decode_neighbours, encode_chunk, encode_chunks, encode_spawn,
};
use orewyn::chunks::{Chunk, ChunkPos, Status, StatusPlan, Step};
use orewyn::world::host::blocks::read;
use orewyn::world::host::types::handles::WorldHandle;

/// The height of the blocks that the `features` step writes; the last step writes one above.
const Y: i32 = 100;

#[orewyn::plugin]
struct Spill;

#[orewyn::handlers]
impl Spill {}

fn step(status: Status, radius: u8, needs: Status, writes: bool) -> Step {
    Step {
        status,
        radius,
        needs,
        writes,
    }
}

/// Where the writer at `from` puts its block in the chunk at `to`: the 9 places of the chunk at
/// `(0, 0)` are x and z 0 to 2.
fn mark(chunk: &mut Chunk, from: ChunkPos, state: u32) {
    let to = chunk.pos;
    let (x, z) = (to.x * 16 + from.x - to.x + 1, to.z * 16 + from.z - to.z + 1);
    chunk.set_block(x, Y, z, state);
}

#[orewyn::provides("orewyn:world-gen/api@0.2")]
impl Spill {
    fn statuses(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
        let plan = StatusPlan::new(Vec::from([
            step(Status::Carvers, 0, Status::Empty, false),
            step(Status::Features, 1, Status::Carvers, true),
            step(Status::Full, 1, Status::Features, false),
        ]));
        Ok(plan.map_err(|e| e.to_string())?.encode())
    }

    fn generate(
        &mut self,
        _world: WorldHandle,
        _about: Vec<u8>,
        chunk: Vec<u8>,
        status: u8,
        neighbours: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let status = Status::from_u8(status).ok_or("unknown status")?;
        let mut chunk = decode_chunk(&chunk).map_err(|e| e.to_string())?;
        chunk.status = status;
        let glowstone = read::state_id("minecraft:glowstone")?;
        let from = chunk.pos;
        match status {
            Status::Features => {
                let mut made = Vec::from([chunk]);
                for near in decode_neighbours(&neighbours).map_err(|e| e.to_string())? {
                    made.push(decode_chunk(&near.chunk).map_err(|e| e.to_string())?);
                }
                made.iter_mut().for_each(|to| mark(to, from, glowstone));
                Ok(encode_chunks(made.iter()))
            }
            Status::Full => {
                chunk.set_block(from.x * 16, Y + 1, from.z * 16, glowstone);
                Ok(encode_chunk(&chunk))
            }
            _ => Ok(encode_chunk(&chunk)),
        }
    }

    fn dimension_types(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<String, String> {
        Ok("minecraft:overworld".to_string())
    }

    fn spawn(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(encode_spawn(Some((8, Y + 2, 8))))
    }
}
