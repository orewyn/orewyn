//! The state combat needs of a living entity, and fall damage.

use super::effect_tick::{Attribute, Modify};
use super::enchant::Enchantment;
use crate::model::{Effect, Effects};

/// What the entity type and game mode say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent entity tags, not a state"
)]
pub struct Traits {
    /// A player: difficulty scales damage and zero damage does nothing.
    pub player: bool,
    /// Creative or spectator: only damage that bypasses invulnerability hurts.
    pub invulnerable: bool,
    /// Its type is fire immune: nothing that burns hurts it.
    pub fire_immune: bool,
    /// In `#fall_damage_immune`.
    pub fall_immune: bool,
    /// In `#freeze_hurts_extra_types`.
    pub freeze_hurts_extra: bool,
    /// In `#inverted_healing_and_harm` (the undead).
    pub inverted_heal_and_harm: bool,
    /// In `#sensitive_to_smite`.
    pub sensitive_to_smite: bool,
    /// In `#sensitive_to_bane_of_arthropods`.
    pub sensitive_to_bane: bool,
    /// In `#sensitive_to_impaling`.
    pub sensitive_to_impaling: bool,
}

/// The sums over the worn armour, plus what the entity type has itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Equipment {
    /// Armour points.
    pub armor: f64,
    /// Armour toughness.
    pub toughness: f64,
    /// Knockback resistance, 0 to 1.
    pub knockback_resistance: f64,
    /// Something is in the head slot.
    pub helmet: bool,
    /// Every enchantment on every worn piece.
    pub enchantments: Vec<Enchantment>,
}

/// A living entity.
#[derive(Debug, Clone, PartialEq)]
pub struct Living {
    /// Hit points; 0 is dead.
    pub health: f32,
    /// Hit points that are lost before health.
    pub absorption: f32,
    /// Maximum health without effects (20 for a player).
    pub base_max_health: f32,
    /// Ticks of invulnerability left.
    pub invulnerable_ticks: u32,
    /// The damage of the hit that started the invulnerability.
    pub last_hurt: f32,
    /// Type and mode.
    pub traits: Traits,
    /// Armour.
    pub equipment: Equipment,
    /// Status effects.
    pub effects: Effects,
}

impl Living {
    /// A healthy entity without equipment or effects.
    #[must_use]
    pub fn new(max_health: f32, traits: Traits) -> Self {
        Self {
            health: max_health,
            absorption: 0.0,
            base_max_health: max_health,
            invulnerable_ticks: 0,
            last_hurt: 0.0,
            traits,
            equipment: Equipment::default(),
            effects: Effects::default(),
        }
    }

    /// Whether health is gone.
    #[must_use]
    pub fn is_dead(&self) -> bool {
        self.health <= 0.0
    }

    /// Maximum health with effects.
    #[must_use]
    pub fn max_health(&self) -> f32 {
        let value = self
            .effects
            .modify(Attribute::MaxHealth, f64::from(self.base_max_health));
        narrow(value.clamp(1.0, 1024.0))
    }

    /// Sets the maximum without effects and clamps what depends on it.
    pub fn set_base_max_health(&mut self, max: f32) {
        self.base_max_health = max;
        self.clamp_to_maxima();
    }

    /// Sets absorption, clamped to what the effects allow.
    pub fn set_absorption(&mut self, amount: f32) {
        let max = self.effects.modify(Attribute::MaxAbsorption, 0.0);
        self.absorption = amount.clamp(0.0, narrow(max.clamp(0.0, 2048.0)));
    }

    /// Heals a living entity up to its maximum; the dead stay dead.
    pub fn heal(&mut self, amount: f32) {
        if self.health > 0.0 {
            self.health = (self.health + amount).clamp(0.0, self.max_health());
        }
    }

    /// Whether food may heal it.
    #[must_use]
    pub fn can_heal(&self) -> bool {
        self.health > 0.0 && self.health < self.max_health()
    }

    /// Counts the invulnerability down, once per tick.
    pub fn tick_invulnerability(&mut self) {
        self.invulnerable_ticks = self.invulnerable_ticks.saturating_sub(1);
    }

    pub(super) fn clamp_to_maxima(&mut self) {
        self.health = self.health.min(self.max_health());
        self.set_absorption(self.absorption);
    }

    /// Whether the effect is active.
    #[must_use]
    pub fn has(&self, effect: Effect) -> bool {
        self.effects.get(effect).is_some()
    }
}

/// The damage of landing after `distance` blocks. `block_modifier` is 1 on
/// plain ground and lower on blocks that soften the landing. The result goes
/// through the pipeline as `minecraft:fall` damage.
#[must_use]
pub fn fall_damage(living: &Living, distance: f64, block_modifier: f32) -> f32 {
    if living.traits.fall_immune {
        return 0.0;
    }
    let safe = living.effects.modify(Attribute::SafeFallDistance, 3.0);
    let power = distance + 1.0e-6 - safe;
    let damage = (power * f64::from(block_modifier)).floor();
    if damage > 0.0 { narrow(damage) } else { 0.0 }
}

/// Java's `(float)` cast of a double.
#[expect(
    clippy::cast_possible_truncation,
    reason = "vanilla narrows the same way"
)]
pub(super) fn narrow(value: f64) -> f32 {
    value as f32
}
