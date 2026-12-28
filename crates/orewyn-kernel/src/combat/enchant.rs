//! The enchantment values that combat reads, from the data.

mod footing;
mod kinds;
mod parse;
mod ranged;
mod special;
mod tools;
pub use tools::works_in;

use std::path::Path;

use super::data::{DataError, read_json};
use kinds::{COUNT, FILES};
pub use kinds::{Enchant, Enchantment};
use parse::parse;
pub use ranged::Shooting;
use tools::Rest;

use super::source::{DamageTag, DamageType};

/// `base + per_level * (level - 1)`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Linear {
    base: f32,
    per_level: f32,
}

impl Linear {
    fn at(self, level: u8) -> f32 {
        self.base + self.per_level * f32::from(level.saturating_sub(1))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Entry {
    protection: Linear,
    /// The protection applies only to damage with this tag.
    only: Option<DamageTag>,
    damage: Linear,
    knockback: Linear,
    armor_effectiveness: Linear,
    sweep_numerator: Linear,
    sweep_denominator: Linear,
    /// The seconds that a direct hit sets the victim alight for.
    ignite: Linear,
    /// The chance that a hit on the wearer is returned, and the damage it then does.
    thorns_chance: Linear,
    thorns_damage: (f32, f32),
    rest: Rest,
    ranged: ranged::Ranged,
    special: special::Special,
}

/// The values of every [`Enchant`].
#[derive(Debug, Clone)]
pub struct EnchantmentValues([Entry; COUNT]);

impl Default for EnchantmentValues {
    fn default() -> Self {
        Self(std::array::from_fn(|_| Entry::default()))
    }
}

impl EnchantmentValues {
    pub(super) fn load(dir: &Path) -> Result<Self, DataError> {
        let mut values = Self::default();
        for ((_, file), entry) in FILES.iter().zip(values.0.iter_mut()) {
            let path = dir.join(format!("{file}.json"));
            *entry = parse(&path, &read_json(&path)?)?;
        }
        Ok(values)
    }

    fn entry(&self, kind: Enchant) -> Entry {
        self.0.get(kind as usize).cloned().unwrap_or_default()
    }

    /// The protection points of one enchantment against a damage type. No
    /// enchantment protects against damage that bypasses invulnerability.
    #[must_use]
    pub fn protection(&self, on: Enchantment, against: &DamageType) -> f32 {
        let entry = self.entry(on.kind);
        let applies = !against.has(DamageTag::BypassesInvulnerability)
            && entry.only.is_none_or(|tag| against.has(tag));
        if applies && entry.protection != Linear::default() {
            entry.protection.at(on.level)
        } else {
            0.0
        }
    }

    /// The attack damage one enchantment adds, if the target qualifies
    /// (`smite`, `arthropod` and `aquatic` say which of the three tags the target has).
    #[must_use]
    pub fn damage(&self, on: Enchantment, smite: bool, arthropod: bool, aquatic: bool) -> f32 {
        let qualifies = match on.kind {
            Enchant::Smite => smite,
            Enchant::BaneOfArthropods => arthropod,
            Enchant::Impaling => aquatic,
            _ => true,
        };
        let entry = self.entry(on.kind);
        if qualifies && entry.damage != Linear::default() {
            entry.damage.at(on.level)
        } else {
            0.0
        }
    }

    /// The knockback one enchantment adds.
    #[must_use]
    pub fn knockback(&self, on: Enchantment) -> f32 {
        let value = self.entry(on.kind).knockback;
        if value == Linear::default() {
            0.0
        } else {
            value.at(on.level)
        }
    }

    /// What one enchantment adds to the armour fraction of the target.
    #[must_use]
    pub fn armor_effectiveness(&self, on: Enchantment) -> f32 {
        let value = self.entry(on.kind).armor_effectiveness;
        if value == Linear::default() {
            0.0
        } else {
            value.at(on.level)
        }
    }

    /// How long one enchantment sets the victim of a direct hit alight, in seconds.
    #[must_use]
    pub fn ignite_seconds(&self, on: Enchantment) -> f32 {
        let value = self.entry(on.kind).ignite;
        if value == Linear::default() {
            0.0
        } else {
            value.at(on.level)
        }
    }

    /// The chance that one worn enchantment hurts the attacker back, with the least and
    /// the most damage it then does.
    #[must_use]
    pub fn thorns(&self, on: Enchantment) -> Option<(f32, (f32, f32))> {
        let entry = self.entry(on.kind);
        (entry.thorns_chance != Linear::default())
            .then(|| (entry.thorns_chance.at(on.level), entry.thorns_damage))
    }

    /// The sweeping damage ratio one enchantment adds.
    #[must_use]
    pub fn sweep_ratio(&self, on: Enchantment) -> f32 {
        let entry = self.entry(on.kind);
        let denominator = entry.sweep_denominator.at(on.level);
        if denominator > 0.0 {
            entry.sweep_numerator.at(on.level) / denominator
        } else {
            0.0
        }
    }
}
