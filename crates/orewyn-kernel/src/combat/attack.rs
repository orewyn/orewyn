//! A melee attack: cooldown, critical, sweep and knockback.

use super::data::CombatData;
use super::effect_tick::{Attribute, Modify};
use super::enchant::Enchantment;
use super::items::WeaponStats;
use super::living::{Living, narrow};
use crate::model::Effect;
use crate::model::{AttributeKind, AttributeModifier};

/// The attacker at the moment of the swing.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about movement, not a state"
)]
pub struct AttackState<'a> {
    /// The attacker, for its effects.
    pub attacker: &'a Living,
    /// Attack damage attribute without items and effects (player: 1).
    pub base_damage: f64,
    /// What plugins added to its `attack_damage`.
    pub changes: &'a [AttributeModifier],
    /// Attack knockback attribute (player: 0).
    pub base_knockback: f32,
    /// The held weapon.
    pub weapon: Option<&'a WeaponStats>,
    /// Its enchantments.
    pub enchantments: &'a [Enchantment],
    /// Ticks since the last attack or item change. Mobs have no cooldown:
    /// give them `u32::MAX`.
    pub ticks_since_reset: u32,
    /// Sprinting.
    pub sprinting: bool,
    /// Standing on a block.
    pub on_ground: bool,
    /// Blocks fallen so far.
    pub fall_distance: f64,
    /// On a ladder or vine.
    pub climbing: bool,
    /// In water.
    pub in_water: bool,
    /// Riding.
    pub riding: bool,
    /// Horizontal movement of the last tick, squared.
    pub horizontal_speed_sq: f64,
    /// Movement speed attribute, for the sweep limit.
    pub movement_speed: f32,
}

/// The food exhaustion of an attack that hurt.
pub const ATTACK_EXHAUSTION: f32 = 0.1;

/// What a swing does to its target.
///
/// When the target was hurt the caller adds [`ATTACK_EXHAUSTION`]; applies
/// `knockback` along the attacker's yaw, then multiplies the attacker's
/// horizontal velocity by 0.6 and stops its sprint; and, on a sweep, hurts
/// each entity [`in_sweep_range`] with [`sweep_damage`] and the default
/// knockback along the same yaw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swing {
    /// The damage to prepare on the target.
    pub damage: f32,
    /// The weapon part without enchantments, which the sweep uses.
    pub base: f32,
    /// How full the cooldown was, 0 to 1.
    pub strength: f32,
    /// A critical hit.
    pub critical: bool,
    /// A sprint hit, which stops the sprint.
    pub sprint_knockback: bool,
    /// Others around the target are hit too.
    pub sweep: bool,
    /// Extra knockback power along the attacker's yaw, 0 for none.
    pub knockback: f32,
    /// For the damage source.
    pub armor_effectiveness: f32,
    /// For the damage source.
    pub disable_blocking_seconds: f32,
}

impl AttackState<'_> {
    /// Ticks until the attack is at full strength.
    #[must_use]
    pub fn cooldown_ticks(&self) -> f32 {
        let item = self.weapon.map_or(0.0, |w| f64::from(w.speed));
        let speed = self
            .attacker
            .effects
            .modify(Attribute::AttackSpeed, 4.0 + item);
        narrow(1.0 / speed.clamp(0.0, 1024.0) * 20.0)
    }

    /// The cooldown scale, 0 to 1.
    #[must_use]
    pub fn strength(&self) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "Java adds an int to a float")]
        let ticks = self.ticks_since_reset as f32;
        ((ticks + 0.5) / self.cooldown_ticks()).clamp(0.0, 1.0)
    }
}

/// `damage` with what the enchantments add against this target.
pub(crate) fn enchanted(
    data: &CombatData,
    on: &[Enchantment],
    target: &Living,
    damage: f32,
) -> f32 {
    let traits = target.traits;
    on.iter().fold(damage, |sum, &e| {
        sum + data.enchantments.damage(
            e,
            traits.sensitive_to_smite,
            traits.sensitive_to_bane,
            traits.sensitive_to_impaling,
        )
    })
}

/// Resolves a swing at a living target. `None` when it would deal nothing.
#[must_use]
pub fn swing(data: &CombatData, state: &AttackState<'_>, target: &Living) -> Option<Swing> {
    let effects = &state.attacker.effects;
    let item = state.weapon.map_or(0.0, |w| f64::from(w.damage));
    let attribute = effects.modify(Attribute::AttackDamage, state.base_damage + item);
    let attribute = AttributeKind::named("attack_damage")
        .map_or(attribute, |a| a.total(attribute, state.changes));
    let mut base = narrow(attribute.clamp(0.0, 2048.0));
    let strength = state.strength();
    let magic = strength * (enchanted(data, state.enchantments, target, base) - base);
    base *= 0.2 + strength * strength * 0.8;
    if base <= 0.0 && magic <= 0.0 {
        return None;
    }
    let full = strength > 0.9;
    let sprint_knockback = state.sprinting && full;
    // ponytail: no mace smash bonus or spear stab; they are new damage paths, add them with their items.
    let critical = full
        && state.fall_distance > 0.0
        && !state.on_ground
        && !state.climbing
        && !state.in_water
        && !state.riding
        && !state.sprinting
        && !state.attacker.has(Effect::Blindness);
    if critical {
        base *= 1.5;
    }
    let limit = f64::from(state.movement_speed) * 2.5;
    let sweep = full
        && !critical
        && !sprint_knockback
        && state.on_ground
        && state.horizontal_speed_sq < limit * limit
        && state.weapon.is_some_and(|w| w.sword);
    let values = &data.enchantments;
    let pushed: f32 = state
        .enchantments
        .iter()
        .map(|&e| values.knockback(e))
        .sum();
    Some(Swing {
        damage: base + magic,
        base,
        strength,
        critical,
        sprint_knockback,
        sweep,
        knockback: f32::midpoint(state.base_knockback, pushed)
            + if sprint_knockback { 0.5 } else { 0.0 },
        armor_effectiveness: state
            .enchantments
            .iter()
            .map(|&e| values.armor_effectiveness(e))
            .sum(),
        disable_blocking_seconds: state.weapon.map_or(0.0, |w| w.disable_blocking_seconds),
    })
}

/// The damage a sweeping swing does to another entity.
#[must_use]
pub fn sweep_damage(
    data: &CombatData,
    state: &AttackState<'_>,
    swing: &Swing,
    other: &Living,
) -> f32 {
    let ratio: f32 = state
        .enchantments
        .iter()
        .map(|&e| data.enchantments.sweep_ratio(e))
        .sum();
    let damage = 1.0 + ratio.clamp(0.0, 1.0) * swing.base;
    enchanted(data, state.enchantments, other, damage) * swing.strength
}

/// An axis-aligned box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// The lowest corner.
    pub min: [f64; 3],
    /// The highest corner.
    pub max: [f64; 3],
}

/// Whether the sweep reaches another entity: its box touches the target's box
/// grown by (1, 0.25, 1), and it is less than 3 blocks from the attacker.
#[must_use]
pub fn in_sweep_range(
    attacker: [f64; 3],
    target: Aabb,
    other: Aabb,
    other_position: [f64; 3],
) -> bool {
    let grown = [1.0, 0.25, 1.0];
    let overlaps = (0..3).all(|i| {
        other.min[i] < target.max[i] + grown[i] && other.max[i] > target.min[i] - grown[i]
    });
    let distance: f64 = (0..3)
        .map(|i| (other_position[i] - attacker[i]).powi(2))
        .sum();
    overlaps && distance < 9.0
}
