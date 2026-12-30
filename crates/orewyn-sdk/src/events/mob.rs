//! `orewyn:world/entity-damage` and `entity-death`: the blows that mobs take, and their death.

use super::decl::{CANCEL, NUMBER, TEXT, event, set_ops, value};
use alloc::string::String;
use alloc::vec::Vec;

use super::build::drops;
use super::damage::{DAMAGE_FIELDS, real};
use super::decisions::FieldDef;
use super::drops::Savable;
use super::drops::{Droppable, Experienced};
use super::world_events::{EventEntity, event_entity};
use super::{BlockDrop, Raised};
use crate::handles::PlayerHandle;
use crate::world::orewyn::plugin::types as t;

/// `orewyn:world/entity-damage`: a mob is about to be hurt. The amounts are those of
/// [`PlayerDamage`](super::PlayerDamage). A cancel keeps the mob unhurt.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityDamage {
    /// Who is hurt.
    pub entity: EventEntity,
    /// The player who did it, if one did.
    pub attacker: Option<PlayerHandle>,
    /// The damage type, such as `minecraft:player_attack`.
    pub kind: String,
    /// Damage that enters the armour stage.
    pub damage: f32,
    /// Armour points.
    pub armor: f32,
    /// Armour toughness.
    pub toughness: f32,
    /// Added to the armour fraction by the weapon.
    pub armor_effectiveness: f32,
    /// The resistance level. 0 is none and 5 stops all damage.
    pub resistance: u32,
    /// Enchantment protection points.
    pub protection: f32,
    /// The absorption hit points that the damage can use.
    pub absorption: f32,
}

/// `orewyn:world/entity-death`: a mob has no health left. A cancel leaves it alive, with
/// full health unless [`set_health`](super::Decisions::set_health) says otherwise.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityDeath {
    /// Who dies.
    pub entity: EventEntity,
    /// The player who dealt the last blow, if one did.
    pub killer: Option<PlayerHandle>,
    /// The mob that dealt the last blow, if no player did. It bit, hit, shot or blew up the
    /// victim. A mob that blew up is named as it was then. Another one that is gone when the
    /// event is raised is not named.
    pub killer_mob: Option<EventEntity>,
    /// Whether `killer_mob` blew up charged, as a creeper that lightning struck.
    pub killer_charged: bool,
    /// The damage type, such as `minecraft:fall`.
    pub kind: String,
    /// What it drops.
    pub drops: Vec<BlockDrop>,
    /// The experience points that it leaves, which drop as orbs.
    pub experience: u32,
    /// Whether the damage bypasses invulnerability, such as the void.
    pub bypasses_invulnerability: bool,
    /// The item ID in the main hand.
    pub main_hand: Option<String>,
    /// The item ID in the off hand.
    pub off_hand: Option<String>,
}

/// The fields of `orewyn:world/entity-death`.
pub const ENTITY_DEATH_FIELDS: &[FieldDef] = &[
    CANCEL,
    value("health", TEXT),
    value("totem", TEXT),
    set_ops("drops"),
    value("experience", NUMBER),
];

event! {
    EntityDamage => "orewyn:world/entity-damage", DAMAGE_FIELDS;
    EntityDeath => "orewyn:world/entity-death", ENTITY_DEATH_FIELDS;
}

impl Droppable for EntityDeath {}
impl Experienced for EntityDeath {}

impl Savable for EntityDeath {}

pub(super) fn damage(r: t::EntityDamageRequest) -> Raised {
    let d = r.hit;
    Raised::EntityDamage(EntityDamage {
        entity: event_entity(r.entity),
        attacker: d.attacker.map(PlayerHandle::from_wit),
        kind: d.kind,
        damage: real(d.damage),
        armor: real(d.armor),
        toughness: real(d.toughness),
        armor_effectiveness: real(d.armor_effectiveness),
        resistance: u32::try_from(d.resistance).unwrap_or(0),
        protection: real(d.protection),
        absorption: real(d.absorption),
    })
}

pub(super) fn death(r: t::EntityDeathRequest) -> Raised {
    Raised::EntityDeath(EntityDeath {
        entity: event_entity(r.entity),
        killer: r.killer.map(PlayerHandle::from_wit),
        killer_mob: r.killer_mob.map(event_entity),
        killer_charged: r.killer_charged,
        kind: r.kind,
        drops: drops(r.drops),
        experience: r.experience,
        bypasses_invulnerability: r.bypasses_invulnerability,
        main_hand: r.main_hand,
        off_hand: r.off_hand,
    })
}
