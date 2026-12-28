//! The reduction stages of a hit and their arithmetic.

/// The inputs of the reduction stages, in the order they run. An event may
/// change any field; [`DamageStages::resolve`] then does the arithmetic.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DamageStages {
    /// Damage that enters the armour stage: after difficulty, shield, helmet
    /// and invulnerability.
    pub damage: f32,
    /// Armour points; 0 when the source bypasses armour.
    pub armor: f32,
    /// Armour toughness.
    pub toughness: f32,
    /// Added to the armour fraction by the weapon.
    pub armor_effectiveness: f32,
    /// Resistance level; 0 is none, 5 stops everything.
    pub resistance: u32,
    /// Enchantment protection points; more than 20 counts as 20.
    pub protection: f32,
    /// Absorption hit points that may be used.
    pub absorption: f32,
}

/// The damage after each stage.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Resolved {
    /// After armour and toughness.
    pub after_armor: f32,
    /// After resistance.
    pub after_resistance: f32,
    /// After enchantments.
    pub after_protection: f32,
    /// Taken from absorption.
    pub absorbed: f32,
    /// Taken from health.
    pub health: f32,
}

impl DamageStages {
    /// Runs the stages with vanilla's arithmetic.
    #[must_use]
    pub fn resolve(&self) -> Resolved {
        let damage = self.damage;
        let toughness = 2.0 + self.toughness / 4.0;
        let real = (self.armor - damage / toughness)
            .max(self.armor * 0.2)
            .min(20.0);
        let fraction = (real / 25.0 + self.armor_effectiveness).clamp(0.0, 1.0);
        let after_armor = damage * (1.0 - fraction);
        #[expect(clippy::cast_precision_loss, reason = "levels are at most 256")]
        let keep = 25.0 - (self.resistance as f32) * 5.0;
        // Without the effect vanilla skips the stage: `x * 25 / 25` is not always `x` in floats.
        let after_resistance = if self.resistance == 0 {
            after_armor
        } else {
            (after_armor * keep / 25.0).max(0.0)
        };
        let protection = self.protection.clamp(0.0, 20.0);
        let after_protection = after_resistance * (1.0 - protection / 25.0);
        let health = (after_protection - self.absorption).max(0.0);
        Resolved {
            after_armor,
            after_resistance,
            after_protection,
            absorbed: after_protection - health,
            health,
        }
    }
}
