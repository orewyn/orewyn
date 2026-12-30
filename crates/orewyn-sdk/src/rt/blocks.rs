//! The export of `orewyn:block/behaviour`: what happened to the claimed blocks of one
//! world, given to the plugin one start at a time.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::guest::state::Single;
use orewyn_shared::world::packed;

use super::{SLOT, Slot};
use crate::blocks::level::{Level, Sections};
use crate::blocks::{BlockState, BlockUse, ItemCost};
use crate::events::{Hand, hit_target};
use crate::handles::{PlayerHandle, WorldHandle};
use crate::rt::instance::Instance;
use crate::world::exports::orewyn::block::behaviour::{Footstep as WitStep, ItemCost as WitCost};
use crate::world::host::types::handles::{PlayerHandle as WitPlayer, WorldHandle as WitWorld};
use crate::{BlockPos, Ctx};

mod held;
mod strike;
pub use held::{held_ends, held_steps, hold_use};
pub use strike::projectile_hit;

static SECTIONS: Single<BTreeMap<WorldHandle, Sections>> = Single::new();

/// Which batch of starts the host gave.
#[derive(Debug, Clone, Copy)]
pub enum Hook {
    /// `random-ticks`.
    RandomTick,
    /// `scheduled-ticks`.
    Scheduled,
    /// `neighbour-changes`.
    Neighbour,
    /// `shapes`.
    Shape,
    /// `placings`.
    Placed,
    /// `removings`.
    Removed,
    /// `block-events`.
    Event,
    /// `entity-contacts`.
    Entity,
    /// `moving-ticks`.
    Moving,
    /// `block-entity-ticks`.
    EntityTick,
}

/// Runs `run` with the level of a world.
pub(super) fn with_level<R>(
    world: WitWorld,
    seed: u64,
    run: impl FnOnce(&mut dyn Instance, &mut Ctx, &mut Level<'_>) -> R,
) -> Result<R, String> {
    let world = WorldHandle::from_wit(world);
    SLOT.with(Slot::default, |s| {
        let (inst, ctx) = s.parts()?;
        let done = SECTIONS.with(BTreeMap::new, |worlds| {
            let mut level = Level::new(world, seed, worlds.entry(world).or_default());
            run(inst, ctx, &mut level)
        });
        Ok(done)
    })
}

pub(super) fn pos(at: u64) -> BlockPos {
    packed::block_at(at)
}

/// A batch function of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the words hold a state ID or two bytes"
)]
pub fn batch(world: WitWorld, seed: u64, hook: Hook, starts: &[u64]) -> Result<(), String> {
    with_level(world, seed, |inst, ctx, level| {
        let paired = matches!(hook, Hook::Placed | Hook::Removed | Hook::Event);
        for start in starts.chunks_exact(if paired { 2 } else { 1 }) {
            let at = pos(start.first().copied().unwrap_or_default());
            let data = start.get(1).copied().unwrap_or_default();
            let old = BlockState(data as u32);
            match hook {
                Hook::RandomTick => inst.random_tick(ctx, level, at),
                Hook::Scheduled => inst.scheduled_tick(ctx, level, at),
                Hook::Neighbour => inst.neighbour_changed(ctx, level, at),
                Hook::Shape => inst.shape_changed(ctx, level, at),
                Hook::Entity => inst.entity_inside(ctx, level, at),
                Hook::Moving => inst.moving_tick(ctx, level, at),
                Hook::EntityTick => inst.block_entity_tick(ctx, level, at),
                Hook::Placed => inst.placed(ctx, level, at, old),
                Hook::Removed => inst.removed(ctx, level, at, old),
                Hook::Event => inst.block_event(ctx, level, at, data as u8, (data >> 8) as u8),
            }
        }
    })
}

/// `bone-meal` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn bone_meal(world: WitWorld, seed: u64, at: u64) -> Result<bool, String> {
    with_level(world, seed, |inst, ctx, level| {
        inst.bone_meal(ctx, level, pos(at))
    })
}

/// `grow-tree` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn grow_tree(world: WitWorld, seed: u64, at: u64) -> Result<bool, String> {
    with_level(world, seed, |inst, ctx, level| {
        inst.grow_tree(ctx, level, pos(at))
    })
}

/// `lightning-strike` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn lightning_strike(world: WitWorld, seed: u64, at: u64) -> Result<bool, String> {
    with_level(world, seed, |inst, ctx, level| {
        inst.lightning_struck(ctx, level, pos(at))
    })
}

/// `build` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn build(
    world: WitWorld,
    seed: u64,
    at: u64,
    head: u32,
    player: Option<WitPlayer>,
) -> Result<bool, String> {
    let player = player.map(PlayerHandle::from_wit);
    with_level(world, seed, |inst, ctx, level| {
        inst.built(ctx, level, pos(at), BlockState(head), player)
    })
}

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

/// `use-block` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn use_block(
    world: WitWorld,
    seed: u64,
    at: u64,
    click: (WitPlayer, u8, (f32, f32, f32), bool),
    item: &str,
) -> Result<Option<WitCost>, String> {
    let used = block_use(click);
    with_level(world, seed, |inst, ctx, level| {
        inst.use_block(ctx, level, pos(at), used, item)
            .map(wit_cost)
    })
}

/// `compost` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn compost(world: WitWorld, seed: u64, at: u64, item: &str) -> Result<bool, String> {
    with_level(world, seed, |inst, ctx, level| {
        inst.composted(ctx, level, pos(at), item)
    })
}

/// The click as the handlers get it.
fn block_use(
    (player, face, (x, y, z), off_hand): (WitPlayer, u8, (f32, f32, f32), bool),
) -> BlockUse {
    BlockUse {
        player: PlayerHandle::from_wit(player),
        face,
        cursor: [x, y, z],
        hand: if off_hand { Hand::Off } else { Hand::Main },
    }
}

fn wit_cost(cost: ItemCost) -> WitCost {
    match cost {
        ItemCost::Keep => WitCost::Keep,
        ItemCost::UseOne => WitCost::UseOne,
        ItemCost::Damage(by) => WitCost::Damage(by),
        ItemCost::Becomes(item) => WitCost::Becomes(item),
    }
}

/// `dispense` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn dispense(
    world: WitWorld,
    seed: u64,
    at: u64,
    facing: u8,
    item: &str,
) -> Result<Option<WitCost>, String> {
    with_level(world, seed, |inst, ctx, level| {
        inst.dispensed(ctx, level, pos(at), facing, item)
            .map(wit_cost)
    })
}
