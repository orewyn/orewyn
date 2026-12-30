//! The events of acts on entities and of projectiles, from the kernel's types to
//! the bindings.

use super::client::{block as position, entity_to_wit, target_to_wit};
use super::events::{drops_to_wit, handle_to_wit};
use crate::kernel::events::wire::{
    BreakCause, BreakLoss, EntityAct, EntityActCall, FishState, Impact, StandAction,
};
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

const fn face(face: u8) -> pe::BlockFace {
    match face {
        0 => pe::BlockFace::Down,
        1 => pe::BlockFace::Up,
        2 => pe::BlockFace::North,
        3 => pe::BlockFace::South,
        4 => pe::BlockFace::West,
        _ => pe::BlockFace::East,
    }
}

pub(super) fn entity_act_to_wit(call: EntityActCall) -> wit::Body {
    match call.act {
        EntityAct::Leash {
            player,
            target,
            fence,
            holder,
        } => wit::Body::LeashEntity(pe::LeashRequest {
            player: handle_to_wit(player),
            target: entity_to_wit(&target),
            fence: fence.map(position),
            holder: holder.as_ref().map(entity_to_wit),
        }),
        EntityAct::Unleash { player, target } => wit::Body::UnleashEntity(pe::UnleashRequest {
            player: handle_to_wit(player),
            target: entity_to_wit(&target),
        }),
        EntityAct::Shear {
            player,
            target,
            drops: taken,
        } => wit::Body::ShearEntity(pe::ShearRequest {
            player: handle_to_wit(player),
            target: entity_to_wit(&target),
            drops: drops_to_wit(taken),
        }),
        EntityAct::Fish {
            player,
            state,
            catch,
            experience,
            hooked,
        } => wit::Body::Fish(pe::FishRequest {
            player: handle_to_wit(player),
            state: match state {
                FishState::Cast => pe::FishState::Cast,
                FishState::Bite => pe::FishState::Bite,
                FishState::ReelIn => pe::FishState::ReelIn,
                FishState::Miss => pe::FishState::Miss,
            },
            catch: drops_to_wit(catch),
            experience,
            hooked: hooked.as_ref().map(target_to_wit),
        }),
        other => other_to_wit(other),
    }
}

fn other_to_wit(act: EntityAct) -> wit::Body {
    match act {
        EntityAct::Shoot {
            player,
            item,
            projectile,
            speed,
        } => wit::Body::Shoot(pe::ShootRequest {
            player: handle_to_wit(player),
            item,
            projectile,
            speed,
        }),
        EntityAct::ProjectileHit {
            projectile,
            shooter,
            impact,
        } => {
            let (entity, block, side) = match impact {
                Impact::Entity(target) => (Some(target_to_wit(&target)), None, None),
                Impact::Block { pos, face: at } => (None, Some(position(pos)), Some(face(at))),
            };
            wit::Body::ProjectileHit(pe::ProjectileImpact {
                projectile: entity_to_wit(&projectile),
                shooter: shooter.map(handle_to_wit),
                entity,
                block,
                face: side,
            })
        }
        other => hanging_to_wit(other),
    }
}

fn hanging_to_wit(act: EntityAct) -> wit::Body {
    match act {
        EntityAct::EditStand {
            player,
            target,
            action,
            item,
        } => wit::Body::EditStand(pe::StandEdit {
            player: handle_to_wit(player),
            target: entity_to_wit(&target),
            action: match action {
                StandAction::Put => pe::StandAction::Put,
                StandAction::Take => pe::StandAction::Take,
                StandAction::Turn => pe::StandAction::Turn,
            },
            item,
        }),
        EntityAct::BreakHanging { player, target } => wit::Body::BreakHanging(pe::HangingBreak {
            player: handle_to_wit(player),
            target: entity_to_wit(&target),
        }),
        EntityAct::PlaceHanging {
            player,
            item,
            block,
            face: at,
        } => wit::Body::PlaceHanging(pe::HangingPlace {
            player: handle_to_wit(player),
            item,
            block: position(block),
            face: face(at),
        }),
        EntityAct::BreakEntity {
            target,
            cause,
            loss,
            player,
        } => wit::Body::BreakEntity(pe::EntityBreak {
            target: entity_to_wit(&target),
            cause: match cause {
                BreakCause::Explosion => pe::BreakCause::Explosion,
                BreakCause::Projectile => pe::BreakCause::Projectile,
                BreakCause::Support => pe::BreakCause::Support,
            },
            loss: match loss {
                BreakLoss::All => pe::BreakLoss::All,
                BreakLoss::Item => pe::BreakLoss::Item,
            },
            player: player.map(handle_to_wit),
        }),
        // The kinds above come through the two functions before.
        _ => wit::Body::Custom(Vec::new()),
    }
}
