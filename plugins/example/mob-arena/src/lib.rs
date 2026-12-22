//! `example:mob-arena`: the Sunken Colosseum, a mob arena world that is baked
//! into the plugin. The game on it waits until a plugin can spawn mobs.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod arena;

use alloc::string::String;
use alloc::vec::Vec;

use loam::kit::blueprint::Blueprint;
use loam::world::host::types::handles::WorldHandle;

#[loam::plugin]
pub struct MobArena {
    /// Built when the first chunk is asked for.
    blueprint: Option<Blueprint>,
}

#[loam::handlers]
impl MobArena {}

#[loam::provides("loam:world-gen/api@0.1")]
impl MobArena {
    fn statuses(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
        Ok(loam::baked::statuses())
    }

    fn generate(
        &mut self,
        _world: WorldHandle,
        _seed: i64,
        chunk: Vec<u8>,
        status: u8,
        _neighbours: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let arena = self.blueprint.get_or_insert_with(arena::build);
        loam::baked::generate(arena, &chunk, status)
    }

    fn dimension_types(&mut self, _world: WorldHandle) -> Result<String, String> {
        Ok(loam::baked::DIMENSION_TYPES.into())
    }

    fn spawn(&mut self, _world: WorldHandle, _seed: i64) -> Result<Vec<u8>, String> {
        Ok(loam::baked::spawn(arena::LOBBY))
    }
}
