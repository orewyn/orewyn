//! `projectile-hit` and `hit-block` of the behaviour export.

use alloc::string::String;

use super::{pos, with_level};
use crate::Vec3;
use crate::blocks::{Strike, StrikeOutcome};
use crate::handles::PlayerHandle;
use crate::world::exports::orewyn::block::behaviour::{
    ProjectileStrike as WitStrike, StrikeOutcome as WitOutcome,
};
use crate::world::host::types::handles::{PlayerHandle as WitPlayer, WorldHandle as WitWorld};

/// `projectile-hit` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn projectile_hit(world: WitWorld, seed: u64, told: WitStrike) -> Result<WitOutcome, String> {
    let (x, y, z) = told.point;
    let strike = Strike {
        face: told.face,
        point: Vec3::new(x, y, z),
        projectile: told.projectile,
        speed: told.speed,
        burns: told.burns,
        may_interact: told.may_interact,
        breaks_blocks: told.breaks_blocks,
        shooter: told.shooter.map(PlayerHandle::from_wit),
    };
    let at = pos(told.at);
    let outcome = with_level(world, seed, |inst, ctx, level| {
        inst.struck(ctx, level, at, &strike)
    })?;
    Ok(match outcome {
        StrikeOutcome::Nothing => WitOutcome::Nothing,
        StrikeOutcome::Prime => WitOutcome::Prime,
        StrikeOutcome::Break => WitOutcome::BreakBlock,
        StrikeOutcome::Rang => WitOutcome::Rang,
        StrikeOutcome::Signal(strength) => WitOutcome::Signal(strength),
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
