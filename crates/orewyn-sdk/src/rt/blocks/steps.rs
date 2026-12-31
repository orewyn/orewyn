//! The players and mobs that step or land on claimed blocks.

use alloc::string::String;
use alloc::vec::Vec;

use super::{pos, with_level};
use crate::events::hit_target;
use crate::world::exports::orewyn::block::behaviour::Footstep as WitStep;
use crate::world::host::types::handles::WorldHandle as WitWorld;

/// `step-ons` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn step_ons(world: WitWorld, seed: u64, steps: Vec<WitStep>) -> Result<(), String> {
    with_level(world, seed, |inst, ctx, level| {
        for step in steps {
            let at = pos(step.at);
            inst.stepped_on(ctx, level, at, &hit_target(step.who), step.sneaking);
        }
    })
}

/// `fall-ons` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn fall_ons(world: WitWorld, seed: u64, falls: Vec<WitStep>) -> Result<(), String> {
    with_level(world, seed, |inst, ctx, level| {
        for fall in falls {
            let at = pos(fall.at);
            inst.fallen_on(ctx, level, at, &hit_target(fall.who), fall.fallen);
        }
    })
}
