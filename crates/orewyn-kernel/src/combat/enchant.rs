//! The enchantment values that combat reads, from the data.

mod added;
mod fishing;
mod footing;
mod kinds;
mod parse;
mod ranged;
mod special;
mod tools;
pub use tools::works_in;

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::data::{DataError, read_json};
use kinds::{COUNT, FILES};
pub use kinds::{Enchant, Enchantment};
use parse::parse;
pub use ranged::Shooting;
use tools::Rest;

use super::source::{DamageTag, DamageType};

/// The mobs that a damage effect is for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Target {
    Undead,
    Arthropod,
    Aquatic,
}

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

    /// Zero for a value that the data leaves out.
    fn or_zero(self, level: u8) -> f32 {
        if self == Self::default() {
            0.0
        } else {
            self.at(level)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Entry {
    protection: Linear,
    /// The protection applies only to damage with this tag.
    only: Option<DamageTag>,
    damage: Linear,
    /// The only mobs that `damage` is added against.
    against: Option<Target>,
    knockback: Linear,
    armor_effectiveness: Linear,
    sweep_numerator: Linear,
    sweep_denominator: Linear,
    /// The seconds that a direct hit sets the victim alight for.
    ignite: Linear,
    /// The chance that a hit on the wearer is returned, and the damage it then does.
    thorns_chance: Linear,
    thorns_damage: (Linear, Linear),
    rest: Rest,
    ranged: ranged::Ranged,
    special: special::Special,
}

/// The values of every [`Enchant`].
#[derive(Debug, Clone)]
pub struct EnchantmentValues {
    /// Vanilla's in the order of [`FILES`], then the added ones.
    entries: Vec<Entry>,
    /// The IDs of the added ones.
    added: Vec<String>,
}

impl Default for EnchantmentValues {
    fn default() -> Self {
        Self {
            entries: vec![Entry::default(); COUNT],
            added: Vec::new(),
        }
    }
}

impl EnchantmentValues {
    /// Vanilla's from `dir`, and those of `added` with the effects that the core runs.
    pub(super) fn load(dir: &Path, added: &BTreeMap<String, Value>) -> Result<Self, DataError> {
        let mut values = Self::default();
        let mut vanilla = Vec::new();
        for ((_, file), entry) in FILES.iter().zip(values.entries.iter_mut()) {
            let path = dir.join(format!("{file}.json"));
            let json = read_json(&path)?;
            *entry = parse(&path, &json)?;
            vanilla.push(json);
        }
        let known = added::Known::new(&vanilla);
        for (id, file) in added {
            values.entries.push(known.entry(id, file));
            values.added.push(id.clone());
        }
        Ok(values)
    }

    /// The enchantment with the ID `id` at `level`, if a fight reads it.
    #[must_use]
    pub fn named(&self, id: &str, level: i32) -> Option<Enchantment> {
        let added = self.added.binary_search_by(|a| a.as_str().cmp(id)).ok();
        match added.and_then(|at| u16::try_from(at).ok()) {
            Some(at) => Enchantment::of(Enchant::Added(at), level),
            None => Enchantment::named(id, level),
        }
    }

    fn get(&self, kind: Enchant) -> Option<&Entry> {
        self.entries.get(kind.index())
    }

    fn entry(&self, kind: Enchant) -> Entry {
        self.get(kind).cloned().unwrap_or_default()
    }

    /// The protection points of one enchantment against a damage type. No
    /// enchantment protects against damage that bypasses invulnerability.
    #[must_use]
    pub fn protection(&self, on: Enchantment, against: &DamageType) -> f32 {
        let entry = self.entry(on.kind);
        let applies = !against.has(DamageTag::BypassesInvulnerability)
            && entry.only.is_none_or(|tag| against.has(tag));
        if applies {
            entry.protection.or_zero(on.level)
        } else {
            0.0
        }
    }

    /// The attack damage one enchantment adds, if the target qualifies
    /// (`smite`, `arthropod` and `aquatic` say which of the three tags the target has).
    #[must_use]
    pub fn damage(&self, on: Enchantment, smite: bool, arthropod: bool, aquatic: bool) -> f32 {
        let entry = self.entry(on.kind);
        let qualifies = match entry.against {
            Some(Target::Undead) => smite,
            Some(Target::Arthropod) => arthropod,
            Some(Target::Aquatic) => aquatic,
            None => true,
        };
        if qualifies {
            entry.damage.or_zero(on.level)
        } else {
            0.0
        }
    }

    /// The knockback one enchantment adds.
    #[must_use]
    pub fn knockback(&self, on: Enchantment) -> f32 {
        self.entry(on.kind).knockback.or_zero(on.level)
    }

    /// What one enchantment adds to the armour fraction of the target.
    #[must_use]
    pub fn armor_effectiveness(&self, on: Enchantment) -> f32 {
        self.entry(on.kind).armor_effectiveness.or_zero(on.level)
    }

    /// How long one enchantment sets the victim of a direct hit alight, in seconds.
    #[must_use]
    pub fn ignite_seconds(&self, on: Enchantment) -> f32 {
        self.entry(on.kind).ignite.or_zero(on.level)
    }

    /// The chance that one worn enchantment hurts the attacker back, with the least and
    /// the most damage it then does.
    #[must_use]
    pub fn thorns(&self, on: Enchantment) -> Option<(f32, (f32, f32))> {
        let entry = self.entry(on.kind);
        let (least, most) = entry.thorns_damage;
        (entry.thorns_chance != Linear::default()).then(|| {
            let damage = (least.at(on.level), most.at(on.level));
            (entry.thorns_chance.at(on.level), damage)
        })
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
