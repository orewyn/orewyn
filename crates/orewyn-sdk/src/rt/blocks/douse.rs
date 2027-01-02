//! The burning players, mobs and arrows that claimed blocks put out.

use alloc::string::String;
use alloc::vec::Vec;

use super::{pos, with_level};
use crate::events::hit_target;
use crate::world::exports::orewyn::block::behaviour::Doused as WitDoused;
use crate::world::host::types::handles::WorldHandle as WitWorld;

/// `douses` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn douses(world: WitWorld, seed: u64, doused: Vec<WitDoused>) -> Result<(), String> {
    with_level(world, seed, |inst, ctx, level| {
        for one in doused {
            let who = hit_target(one.who);
            inst.doused(ctx, level, pos(one.at), &who, one.may_interact);
        }
    })
}
