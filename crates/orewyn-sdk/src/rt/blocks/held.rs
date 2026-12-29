//! The exports of a `held-use` claim.

use alloc::string::String;
use alloc::vec::Vec;

use super::{pos, with_level};
use crate::blocks::{BlockUse, HeldUse};
use crate::events::Hand;
use crate::handles::PlayerHandle;
use crate::world::exports::orewyn::block::behaviour::HeldUse as WitHeld;
use crate::world::host::types::handles::{PlayerHandle as WitPlayer, WorldHandle as WitWorld};

fn hand(off_hand: bool) -> Hand {
    if off_hand { Hand::Off } else { Hand::Main }
}

/// `hold-use` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn hold_use(
    world: WitWorld,
    seed: u64,
    at: u64,
    player: WitPlayer,
    face: u8,
    off_hand: bool,
    item: &str,
) -> Result<u32, String> {
    let player = PlayerHandle::from_wit(player);
    let hand = hand(off_hand);
    let used = BlockUse { player, face, hand };
    with_level(world, seed, |inst, ctx, level| {
        inst.hold_use(ctx, level, pos(at), used, item)
    })
}

fn held(wit: &WitHeld) -> HeldUse {
    HeldUse {
        player: PlayerHandle::from_wit(wit.player),
        face: wit.face,
        hand: hand(wit.off_hand),
        ticks: wit.ticks,
    }
}

/// `held-steps` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn held_steps(world: WitWorld, seed: u64, uses: &[WitHeld]) -> Result<Vec<u32>, String> {
    with_level(world, seed, |inst, ctx, level| {
        uses.iter()
            .map(|u| inst.held_use(ctx, level, pos(u.at), held(u), &u.item))
            .collect()
    })
}

/// `held-ends` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn held_ends(world: WitWorld, seed: u64, uses: &[WitHeld]) -> Result<(), String> {
    with_level(world, seed, |inst, ctx, level| {
        for u in uses {
            inst.held_use_ended(ctx, level, pos(u.at), held(u), &u.item);
        }
    })
}
