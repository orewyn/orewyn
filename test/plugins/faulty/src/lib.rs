//! `test:faulty`: a world generator that traps, for the tests of a plugin that a world uses.
//! A copy traps on its tenth chunk step, and every copy traps on the chunk 3 3.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::chunks::codec::{decode_chunk, encode_chunk, encode_spawn};
use orewyn::chunks::{BlockPos, Status, StatusPlan};
use orewyn::world::host::types::handles::WorldHandle;

#[orewyn::plugin]
#[derive(Default)]
struct Faulty {
    steps: u32,
}

#[orewyn::handlers]
impl Faulty {}

#[orewyn::provides("orewyn:world-gen/api@0.2")]
impl Faulty {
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
        self.steps += 1;
        assert!(self.steps % 10 != 0, "every tenth step");
        assert!((chunk.pos.x, chunk.pos.z) != (3, 3), "the bad chunk");
        chunk.status = status;
        Ok(encode_chunk(&chunk))
    }

    fn dimension_types(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<String, String> {
        Ok("minecraft:overworld".to_string())
    }

    fn spawn(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(encode_spawn(Some(BlockPos::new(0, 64, 0))))
    }
}
