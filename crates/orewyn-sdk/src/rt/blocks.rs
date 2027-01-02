//! The export of `orewyn:block/behaviour`: what happened to the claimed blocks of one
//! world, given to the plugin one start at a time.

use alloc::collections::BTreeMap;
use alloc::string::String;

use orewyn_shared::guest::state::Single;
use orewyn_shared::world::packed;

use super::{SLOT, Slot};
use crate::blocks::level::{Level, Sections};
use crate::blocks::{BlockState, BlockUse, Dispense, ItemCost, Side};
use crate::events::Hand;
use crate::handles::{PlayerHandle, WorldHandle};
use crate::rt::instance::Instance;
use crate::world::exports::orewyn::block::behaviour::{
    DispenseAnswer as WitDispense, ItemCost as WitCost,
};
use crate::world::host::types::handles::{PlayerHandle as WitPlayer, WorldHandle as WitWorld};
use crate::{BlockPos, Ctx};

mod compost;
mod douse;
mod held;
mod steps;
mod strike;
mod weather;
pub use compost::compost;
pub use douse::douses;
pub use held::{held_ends, held_steps, hold_use};
pub use steps::{fall_ons, step_ons};
pub use strike::projectile_hit;
pub use weather::weather_ticks;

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
    /// `visits`.
    Visit,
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
        let single = matches!(
            hook,
            Hook::RandomTick
                | Hook::Scheduled
                | Hook::Entity
                | Hook::Moving
                | Hook::EntityTick
                | Hook::Visit
        );
        for start in starts.chunks_exact(if single { 1 } else { 2 }) {
            let at = pos(start.first().copied().unwrap_or_default());
            let data = start.get(1).copied().unwrap_or_default();
            let state = BlockState(data as u32);
            match hook {
                Hook::RandomTick => inst.random_tick(ctx, level, at),
                Hook::Scheduled => inst.scheduled_tick(ctx, level, at),
                Hook::Neighbour => inst.neighbour_changed(ctx, level, at, state),
                Hook::Shape => inst.shape_changed(ctx, level, at, side(data)),
                Hook::Entity => inst.entity_inside(ctx, level, at),
                Hook::Moving => inst.moving_tick(ctx, level, at),
                Hook::EntityTick => inst.block_entity_tick(ctx, level, at),
                Hook::Visit => inst.visited(ctx, level, at),
                Hook::Placed => inst.placed(ctx, level, at, state),
                Hook::Removed => inst.removed(ctx, level, at, state),
                Hook::Event => inst.block_event(ctx, level, at, data as u8, (data >> 8) as u8),
            }
        }
    })
}

/// The side that a `shapes` word numbers.
fn side(word: u64) -> Side {
    let at = usize::try_from(word).unwrap_or(usize::MAX);
    Side::ALL.get(at).copied().unwrap_or(Side::Down)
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

/// `hit-block` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn hit_block(world: WitWorld, seed: u64, at: u64, player: WitPlayer) -> Result<(), String> {
    let player = PlayerHandle::from_wit(player);
    with_level(world, seed, |inst, ctx, level| {
        inst.hit_block(ctx, level, pos(at), player);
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
) -> Result<Option<WitDispense>, String> {
    with_level(world, seed, |inst, ctx, level| {
        inst.dispensed(ctx, level, pos(at), facing, item)
            .map(|answer| match answer {
                Dispense::Used(cost) => WitDispense::Used(wit_cost(cost)),
                Dispense::Refused => WitDispense::Refused,
            })
    })
}
