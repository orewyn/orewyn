//! What a damage event carries.

use super::target_call::TargetEntity;
pub use crate::kernel::plugin_input::EventEntity;
use orewyn_contracts::contracts::Handle;

/// What a damage event carries (`orewyn:player/damage`): the victim, the source and the
/// inputs of the reduction stages in thousandths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageCall {
    /// Who is hurt. Never live for a mob.
    pub player: Handle,
    /// The mob that is hurt, if it is no player (`orewyn:world/entity-damage`).
    pub mob: Option<EventEntity>,
    /// The player who did it.
    pub attacker: Option<Handle>,
    /// The mob that hurt a player.
    pub attacker_mob: Option<TargetEntity>,
    /// The damage type, such as `minecraft:player_attack`.
    pub kind: String,
    /// The number of the blow that waits.
    pub seq: u64,
    /// Damage that enters the armour stage.
    pub damage: i64,
    /// Armour points.
    pub armor: i64,
    /// Armour toughness.
    pub toughness: i64,
    /// Added to the armour fraction by the weapon.
    pub armor_effectiveness: i64,
    /// Resistance level, a whole number.
    pub resistance: i64,
    /// Enchantment protection points.
    pub protection: i64,
    /// Absorption hit points that may be used.
    pub absorption: i64,
}

/// What `orewyn:world/entity-death` carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobDeathCall {
    /// Who dies.
    pub entity: EventEntity,
    /// The player who dealt the last blow.
    pub killer: Option<Handle>,
    /// The mob that did, if no player did.
    pub killer_mob: Option<EventEntity>,
    /// Whether it blew up charged.
    pub killer_charged: bool,
    /// What a plugin can know to save it.
    pub doomed: super::life_call::Doomed,
    /// The damage type, such as `minecraft:fall`.
    pub kind: String,
    /// What it drops: each item and how many.
    pub drops: Vec<(String, u32)>,
    /// The experience points that it leaves.
    pub experience: u32,
    /// The number of the death that waits.
    pub(crate) seq: u64,
}
