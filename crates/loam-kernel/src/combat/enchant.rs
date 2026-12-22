//! The enchantment values that combat reads, from the data.

use std::path::Path;

use serde_json::Value;

use super::data::{DataError, content, read_json};
use super::source::{DamageTag, DamageType};

/// An enchantment that changes a combat number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enchant {
    /// Protection.
    Protection,
    /// Blast protection.
    BlastProtection,
    /// Fire protection.
    FireProtection,
    /// Feather falling.
    FeatherFalling,
    /// Projectile protection.
    ProjectileProtection,
    /// Sharpness.
    Sharpness,
    /// Smite.
    Smite,
    /// Bane of arthropods.
    BaneOfArthropods,
    /// Knockback.
    Knockback,
    /// Sweeping edge.
    SweepingEdge,
    /// Breach.
    Breach,
}

/// One enchantment on an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enchantment {
    /// Which one.
    pub kind: Enchant,
    /// The level, from 1.
    pub level: u8,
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
}

const COUNT: usize = 11;

const FILES: [(Enchant, &str); COUNT] = [
    (Enchant::Protection, "protection"),
    (Enchant::BlastProtection, "blast_protection"),
    (Enchant::FireProtection, "fire_protection"),
    (Enchant::FeatherFalling, "feather_falling"),
    (Enchant::ProjectileProtection, "projectile_protection"),
    (Enchant::Sharpness, "sharpness"),
    (Enchant::Smite, "smite"),
    (Enchant::BaneOfArthropods, "bane_of_arthropods"),
    (Enchant::Knockback, "knockback"),
    (Enchant::SweepingEdge, "sweeping_edge"),
    (Enchant::Breach, "breach"),
];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Entry {
    protection: Linear,
    /// The protection applies only to damage with this tag.
    only: Option<DamageTag>,
    damage: Linear,
    knockback: Linear,
    armor_effectiveness: Linear,
    sweep_numerator: Linear,
    sweep_denominator: Linear,
}

/// The values of every [`Enchant`].
#[derive(Debug, Clone, Default)]
pub struct EnchantmentValues([Entry; COUNT]);

impl EnchantmentValues {
    pub(super) fn load(dir: &Path) -> Result<Self, DataError> {
        let mut values = Self::default();
        for ((_, file), entry) in FILES.iter().zip(values.0.iter_mut()) {
            let path = dir.join(format!("{file}.json"));
            *entry = parse(&path, &read_json(&path)?["effects"])?;
        }
        Ok(values)
    }

    fn entry(&self, kind: Enchant) -> Entry {
        self.0.get(kind as usize).copied().unwrap_or_default()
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
    /// (`smite` and `arthropod` say which of the two tags the target has).
    #[must_use]
    pub fn damage(&self, on: Enchantment, smite: bool, arthropod: bool) -> f32 {
        let qualifies = match on.kind {
            Enchant::Smite => smite,
            Enchant::BaneOfArthropods => arthropod,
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

fn parse(path: &Path, effects: &Value) -> Result<Entry, DataError> {
    let mut entry = Entry::default();
    let first = |key: &str| &effects[key][0];
    let protection = first("minecraft:damage_protection");
    if !protection.is_null() {
        entry.protection = linear(path, &protection["effect"]["value"])?;
        let tags = protection["requirements"]["predicate"]["tags"].as_array();
        for required in tags.into_iter().flatten() {
            if required["expected"] == Value::Bool(true) {
                let id = required["id"].as_str().unwrap_or_default();
                let name = id.strip_prefix("#minecraft:").unwrap_or(id);
                let tag = DamageTag::ALL.iter().find(|(_, file)| *file == name);
                entry.only = Some(tag.ok_or_else(|| content(path, format!("tag {id}")))?.0);
            }
        }
    }
    for (key, slot) in [
        ("minecraft:damage", &mut entry.damage),
        ("minecraft:knockback", &mut entry.knockback),
        (
            "minecraft:armor_effectiveness",
            &mut entry.armor_effectiveness,
        ),
    ] {
        if !first(key).is_null() {
            *slot = linear(path, &first(key)["effect"]["value"])?;
        }
    }
    let attribute = first("minecraft:attributes");
    if attribute["attribute"] == "minecraft:sweeping_damage_ratio" {
        entry.sweep_numerator = linear(path, &attribute["amount"]["numerator"])?;
        entry.sweep_denominator = linear(path, &attribute["amount"]["denominator"])?;
    }
    Ok(entry)
}

fn linear(path: &Path, value: &Value) -> Result<Linear, DataError> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "vanilla reads them as floats"
    )]
    let number = |key: &str| {
        value[key]
            .as_f64()
            .map(|v| v as f32)
            .ok_or_else(|| content(path, format!("no linear {key}")))
    };
    Ok(Linear {
        base: number("base")?,
        per_level: number("per_level_above_first")?,
    })
}
