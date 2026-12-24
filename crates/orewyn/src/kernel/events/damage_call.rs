//! What a damage event carries.

use crate::plugin::contracts::Handle;

/// What a damage event carries (`orewyn:player/damage`): the victim, the source and the
/// inputs of the reduction stages in thousandths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DamageCall {
    /// Who is hurt.
    pub player: Handle,
    /// The player who did it.
    pub attacker: Option<Handle>,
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
