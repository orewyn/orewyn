//! The lid of a container that viewers open and close.

use orewyn_shared::world::behaviour::Lid;

use super::{Class, Sounds};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

pub(crate) fn lid(w: &World<'_>, sounds: &Sounds, state: State, open: bool) -> Option<Lid> {
    let name = w.name(state);
    let barrel = w.is(state, "BarrelBlock");
    let moves = w.is(state, "ChestBlock")
        || w.is(state, "EnderChestBlock")
        || w.is(state, "ShulkerBoxBlock");
    if !barrel && !moves {
        return None;
    }
    Some(Lid {
        sound: sounds.toggle(name, Class::Container, open),
        event: moves.then(|| sounds.block_id(name)).flatten(),
        state: barrel.then(|| w.with(state, "open", if open { "true" } else { "false" })),
    })
}
