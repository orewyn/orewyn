//! `orewyn:player/attack` and `interact-entity`: a melee swing at, and a use of, a player or
//! an entity
//! ([ADR-0435](../../../../docs/adr/ADR-0435-hit-and-use-events-name-any-entity.md)).

use alloc::string::String;

use super::decisions::{Cancellable, FieldDef, Kind, Rule};
use super::{Event, Hand, Raised};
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
    /// Its UUID, which names it for [`Ctx::entity_data`](crate::Ctx::entity_data). 0 for a
    /// minecart.
    pub uuid: u128,
    /// Where it is.
    pub position: Vec3,
    /// The width of its hit box in blocks, the wider of the two sides of the ground. 0 for an
    /// entity that has no hit box, such as a display.
    pub width: f64,
    /// The height of its hit box in blocks, from `position` up for one that stands.
    pub height: f64,
}

/// Who or what a player hits or uses.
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

/// The fields of `orewyn:player/attack`.
const ATTACK_FIELDS: &[FieldDef] = &[FieldDef {
    field: "cancel",
    rule: Rule::Veto,
    kinds: &[Kind::Allow, Kind::Cancel],
}];

impl Event for PlayerAttack {
    const NAME: &'static str = "orewyn:player/attack";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerAttack(e) => Some(e),
            _ => None,
        }
    }
}

impl Cancellable for PlayerAttack {
    const FIELDS: &'static [FieldDef] = ATTACK_FIELDS;
}

impl Event for PlayerInteractEntity {
    const NAME: &'static str = "orewyn:player/interact-entity";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerInteractEntity(e) => Some(e),
            _ => None,
        }
    }
}

// The same one `cancel` field as an attack.
impl Cancellable for PlayerInteractEntity {
    const FIELDS: &'static [FieldDef] = ATTACK_FIELDS;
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

pub(super) fn hit_target(target: pe::HitTarget) -> HitTarget {
    match target {
        pe::HitTarget::Player(p) => HitTarget::Player(PlayerHandle::from_wit(p)),
        pe::HitTarget::Entity(e) => HitTarget::Entity(TargetEntity {
            kind: e.kind,
            plugin: e.plugin,
            number: e.number,
            uuid: (u128::from(e.uuid_high) << 64) | u128::from(e.uuid_low),
            position: [e.position.x, e.position.y, e.position.z].into(),
            width: e.width,
            height: e.height,
        }),
    }
}
