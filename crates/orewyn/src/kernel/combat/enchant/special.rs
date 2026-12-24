//! What enchantments add to the attacks of a mace and a spear.

use std::path::Path;

use serde_json::Value;

use super::{Enchantment, EnchantmentValues, Linear, tools};
use crate::kernel::combat::data::{DataError, content};

/// The knockback of a wind burst: by level, and past the listed levels a line.
#[derive(Debug, Clone, PartialEq)]
struct Burst {
    listed: Vec<f32>,
    beyond: Linear,
}

/// The parts of one enchantment's data about a smash and a stab.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Special {
    /// The damage a smash gains for each block fallen.
    smash: Option<Linear>,
    burst: Option<Burst>,
    /// The exhaustion and the speed forward of a lunge.
    lunge: Option<(Linear, Linear)>,
}

impl EnchantmentValues {
    fn special(&self, on: Enchantment) -> Option<&Special> {
        self.0.get(on.kind as usize).map(|e| &e.special)
    }

    /// The damage that one enchantment adds to a smash for each block fallen.
    #[must_use]
    pub fn smash_per_block(&self, on: Enchantment) -> f32 {
        let smash = self.special(on).and_then(|s| s.smash);
        smash.map_or(0.0, |s| s.at(on.level))
    }

    /// The knockback multiplier of the wind burst that one enchantment sets off.
    #[must_use]
    pub fn wind_burst(&self, on: Enchantment) -> Option<f64> {
        let burst = self.special(on)?.burst.as_ref()?;
        let at = usize::from(on.level).checked_sub(1)?;
        let listed = burst.listed.get(at).copied();
        Some(f64::from(
            listed.unwrap_or_else(|| burst.beyond.at(on.level)),
        ))
    }

    /// The food exhaustion and the speed forward of the lunge of one enchantment.
    #[must_use]
    pub fn lunge(&self, on: Enchantment) -> Option<(f32, f64)> {
        let (exhaustion, speed) = self.special(on)?.lunge?;
        Some((exhaustion.at(on.level), f64::from(speed.at(on.level))))
    }
}

/// Reads them from the effects of one enchantment's file.
pub(super) fn parse(path: &Path, effects: &Value) -> Result<Special, DataError> {
    let mut special = Special::default();
    let smash = &effects["minecraft:smash_damage_per_fallen_block"][0]["effect"]["value"];
    if !smash.is_null() {
        special.smash = Some(super::parse::linear(path, smash)?);
    }
    let after = &effects["minecraft:post_attack"][0]["effect"];
    if after["type"] == "minecraft:explode" {
        let multiplier = &after["knockback_multiplier"];
        let values = multiplier["values"].as_array();
        let listed = values.into_iter().flatten();
        special.burst = Some(Burst {
            listed: listed
                .map(|v| tools::number(path, v))
                .collect::<Result<_, _>>()?,
            beyond: super::parse::linear(path, &multiplier["fallback"])?,
        });
    }
    let stab = &effects["minecraft:post_piercing_attack"][0]["effect"]["effects"];
    let mut parts = stab.as_array().into_iter().flatten();
    if parts.clone().next().is_some() {
        let mut part = |kind: &str, value: &str| {
            let found = parts.find(|p| p["type"] == kind);
            let found = found.ok_or_else(|| content(path, "a lunge without its parts"))?;
            super::parse::linear(path, &found[value])
        };
        // In the order of the file.
        let exhaustion = part("minecraft:apply_exhaustion", "amount")?;
        let speed = part("minecraft:apply_impulse", "magnitude")?;
        special.lunge = Some((exhaustion, speed));
    }
    Ok(special)
}
