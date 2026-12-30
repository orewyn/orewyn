//! The acts, as the host sends them.

use super::{
    BreakEntity, Impact, PlayerBreakHanging, PlayerEditStand, PlayerFish, PlayerLeashEntity,
    PlayerPlaceHanging, PlayerShearEntity, PlayerShoot, PlayerUnleashEntity, ProjectileHit,
};
use crate::BlockPos;
use crate::events::build::drops;
use crate::events::hit::hit_target;
use crate::events::{BlockFace, HitTarget, Raised, TargetEntity};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

const fn position(p: pe::BlockPosition) -> BlockPos {
    BlockPos::new(p.x, p.y, p.z)
}

fn entity(e: pe::TargetEntity) -> TargetEntity {
    match hit_target(pe::HitTarget::Entity(e)) {
        HitTarget::Entity(e) => e,
        // The case above is the only one that comes out of an entity.
        HitTarget::Player(_) => TargetEntity::default(),
    }
}

pub(in crate::events) fn leash(r: pe::LeashRequest) -> Raised {
    Raised::PlayerLeashEntity(PlayerLeashEntity {
        player: PlayerHandle::from_wit(r.player),
        target: entity(r.target),
        fence: r.fence.map(position),
        holder: r.holder.map(entity),
    })
}

pub(in crate::events) fn unleash(r: pe::UnleashRequest) -> Raised {
    Raised::PlayerUnleashEntity(PlayerUnleashEntity {
        player: PlayerHandle::from_wit(r.player),
        target: entity(r.target),
    })
}

pub(in crate::events) fn shear(r: pe::ShearRequest) -> Raised {
    Raised::PlayerShearEntity(PlayerShearEntity {
        player: PlayerHandle::from_wit(r.player),
        target: entity(r.target),
        drops: drops(r.drops),
    })
}

pub(in crate::events) fn fish(r: pe::FishRequest) -> Raised {
    Raised::PlayerFish(PlayerFish {
        player: PlayerHandle::from_wit(r.player),
        state: r.state,
        catch: drops(r.catch),
        experience: r.experience,
        hooked: r.hooked.map(hit_target),
    })
}

pub(in crate::events) fn shoot(r: pe::ShootRequest) -> Raised {
    Raised::PlayerShoot(PlayerShoot {
        player: PlayerHandle::from_wit(r.player),
        item: r.item,
        projectile: r.projectile,
        speed: r.speed,
    })
}

pub(in crate::events) fn projectile_hit(r: pe::ProjectileImpact) -> Raised {
    let impact = match r.entity {
        Some(target) => Impact::Entity(hit_target(target)),
        None => Impact::Block {
            block: r.block.map(position).unwrap_or_default(),
            face: r.face.unwrap_or(BlockFace::Up),
        },
    };
    Raised::ProjectileHit(ProjectileHit {
        projectile: entity(r.projectile),
        shooter: r.shooter.map(PlayerHandle::from_wit),
        impact,
    })
}

pub(in crate::events) fn edit_stand(r: pe::StandEdit) -> Raised {
    Raised::PlayerEditStand(PlayerEditStand {
        player: PlayerHandle::from_wit(r.player),
        target: entity(r.target),
        action: r.action,
        item: r.item,
    })
}

pub(in crate::events) fn break_hanging(r: pe::HangingBreak) -> Raised {
    Raised::PlayerBreakHanging(PlayerBreakHanging {
        player: PlayerHandle::from_wit(r.player),
        target: entity(r.target),
    })
}

pub(in crate::events) fn break_entity(r: pe::EntityBreak) -> Raised {
    Raised::BreakEntity(BreakEntity {
        target: entity(r.target),
        cause: r.cause,
        loss: r.loss,
        player: r.player.map(PlayerHandle::from_wit),
    })
}

pub(in crate::events) fn place_hanging(r: pe::HangingPlace) -> Raised {
    Raised::PlayerPlaceHanging(PlayerPlaceHanging {
        player: PlayerHandle::from_wit(r.player),
        item: r.item,
        block: position(r.block),
        face: r.face,
    })
}
