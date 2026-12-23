//! `example:mob-arena`: the Sunken Colosseum, a mob arena world that is baked
//! into the plugin. The game on it waits until a plugin can spawn mobs.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod arena;

use alloc::string::String;
use alloc::vec::Vec;

use orewyn::satchel::blueprint::Blueprint;
use orewyn::world::host::types::handles::WorldHandle;

#[orewyn::plugin]
pub struct MobArena {
    /// Built when the first chunk is asked for.
    blueprint: Option<Blueprint>,
}

#[orewyn::handlers]
impl MobArena {}

#[orewyn::provides("orewyn:world-gen/api@0.1")]
impl MobArena {
    fn statuses(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
        Ok(orewyn::baked::statuses())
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
        orewyn::baked::generate(arena, &chunk, status)
    }

    fn dimension_types(&mut self, _world: WorldHandle) -> Result<String, String> {
        Ok(orewyn::baked::DIMENSION_TYPES.into())
    }

    fn spawn(&mut self, _world: WorldHandle, _seed: i64) -> Result<Vec<u8>, String> {
        Ok(orewyn::baked::spawn(arena::LOBBY))
    }
}
