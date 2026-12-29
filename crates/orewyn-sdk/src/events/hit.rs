//! `orewyn:player/attack` and `interact-entity`: a melee swing at, and a use of, a player or
//! an entity
//! ([ADR-0435](../../../../docs/adr/ADR-0435-hit-and-use-events-name-any-entity.md)).

use super::decl::event;
use alloc::string::String;

use super::player::MOVE_FIELDS;
use super::{Hand, Raised};
use crate::Uuid;
use crate::Vec3;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// An entity that is not a player.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TargetEntity {
    /// Its type, without `minecraft:`, such as `item_frame`.
    pub kind: String,
    /// The plugin that spawned it, or empty.
    pub plugin: String,
    /// That plugin's number for it, or 0.
    pub number: u32,
    /// Its UUID, which names it for [`Ctx::entity_data`](crate::Ctx::entity_data). The nil
    /// UUID for a minecart.
    pub uuid: Uuid,
    /// Where it is.
    pub position: Vec3,
    /// The width of its hit box in blocks, the wider of the two sides of the ground. 0 for an
    /// entity that has no hit box, such as a display.
    pub width: f64,
    /// The height of its hit box in blocks, from `position` up for one that stands.
    pub height: f64,
}

/// Who or what a player hits or uses, or who is on a claimed block.
// closed: whatever a player hits or uses is a player or another entity.
#[derive(Debug, Clone, PartialEq)]
pub enum HitTarget {
    /// A player.
    Player(PlayerHandle),
    /// Any other entity, such as an armour stand, an item frame or an interaction entity.
    Entity(TargetEntity),
}

/// `orewyn:player/attack`: a player swings at a player or an entity. A cancel leaves the
/// target alone.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerAttack {
    /// The attacker.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// Who or what is hit.
    pub target: HitTarget,
}

/// `orewyn:player/interact-entity`: a player uses a player or an entity. A cancel leaves it
/// as it is.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerInteractEntity {
    /// Who uses it.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The hand that uses it.
    pub hand: Hand,
    /// Who or what is used.
    pub target: HitTarget,
}

event! {
    PlayerAttack => "orewyn:player/attack", MOVE_FIELDS;
    PlayerInteractEntity => "orewyn:player/interact-entity", MOVE_FIELDS;
}

/// The typed event of a swing.
pub(super) fn attack(player: PlayerHandle, seq: u64, target: pe::HitTarget) -> Raised {
    Raised::PlayerAttack(PlayerAttack {
        player,
        seq,
        target: hit_target(target),
    })
}

/// The typed event of a use of an entity.
pub(super) fn interact(player: PlayerHandle, seq: u64, used: pe::EntityUse) -> Raised {
    Raised::PlayerInteractEntity(PlayerInteractEntity {
        player,
        seq,
        hand: used.hand,
        target: hit_target(used.target),
    })
}

pub(crate) fn hit_target(target: pe::HitTarget) -> HitTarget {
    match target {
        pe::HitTarget::Player(p) => HitTarget::Player(PlayerHandle::from_wit(p)),
        pe::HitTarget::Entity(e) => HitTarget::Entity(target_entity(e)),
    }
}

pub(super) fn target_entity(e: pe::TargetEntity) -> TargetEntity {
    TargetEntity {
        kind: e.kind,
        plugin: e.plugin,
        number: e.number,
        uuid: Uuid::halves(e.uuid_high, e.uuid_low),
        position: [e.position.x, e.position.y, e.position.z].into(),
        width: e.width,
        height: e.height,
    }
}
