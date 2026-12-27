//! What enchantments do to a bow, a crossbow and a trident and to what they send off.

use std::path::Path;

use serde_json::Value;

use super::{Enchantment, EnchantmentValues, Linear, tools};
use crate::kernel::combat::data::DataError;

/// Seconds that a crossbow takes to load without Quick Charge.
const LOAD_SECONDS: f32 = 1.25;

/// The parts of one enchantment's data about shooting.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Ranged {
    damage: Option<Linear>,
    knockback: Option<Linear>,
    /// The seconds that what it shoots burns.
    ignite: Option<f32>,
    keeps_arrows: bool,
    projectiles: Option<Linear>,
    spread: Option<Linear>,
    piercing: Option<Linear>,
    /// What it adds to the seconds of loading.
    charge: Option<Linear>,
    loyalty: Option<Linear>,
    riptide: bool,
    channeling: bool,
}

/// What the enchantments of a weapon make of one shot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shooting {
    /// What is added to an arrow's damage for each block of its speed a tick.
    pub damage: f32,
    /// The extra knockback.
    pub knockback: f32,
    /// The arrow burns.
    pub burns: bool,
    /// A plain arrow is not used up.
    pub infinite: bool,
    /// The arrows of one shot.
    pub projectiles: u8,
    /// The degrees between the outer arrows and the middle one.
    pub spread: f32,
    /// The entities that an arrow flies through.
    pub piercing: u8,
    /// Ticks until a crossbow is loaded.
    pub load_ticks: u64,
    /// How fast a thrown trident comes back; 0 for one that does not.
    pub loyalty: u8,
    /// The level of Riptide, which carries the thrower along; 0 without it.
    pub riptide: u8,
    /// A thrown trident calls lightning on what it hits in a thunderstorm.
    pub channeling: bool,
}

impl Default for Shooting {
    /// What a weapon without enchantments shoots.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "25 ticks"
    )]
    fn default() -> Self {
        Self {
            damage: 0.0,
            knockback: 0.0,
            burns: false,
            infinite: false,
            projectiles: 1,
            spread: 0.0,
            piercing: 0,
            load_ticks: (LOAD_SECONDS * 20.0) as u64,
            loyalty: 0,
            riptide: 0,
            channeling: false,
        }
    }
}

impl EnchantmentValues {
    /// What a weapon with the enchantments `on` shoots.
    #[must_use]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "small whole numbers, not negative"
    )]
    pub fn shooting(&self, on: &[Enchantment]) -> Shooting {
        let sum = |of: fn(&Ranged) -> Option<Linear>| -> f32 {
            let values = on.iter().filter_map(|e| {
                let ranged = &self.0.get(e.kind as usize)?.ranged;
                Some(of(ranged)?.at(e.level))
            });
            values.sum()
        };
        let any = |has: fn(&Ranged) -> bool| {
            let mut all = on.iter().filter_map(|e| self.0.get(e.kind as usize));
            all.any(|e| has(&e.ranged))
        };
        let riptide = on.iter().find(|e| {
            let entry = self.0.get(e.kind as usize);
            entry.is_some_and(|entry| entry.ranged.riptide)
        });
        let ticks = ((LOAD_SECONDS + sum(|r| r.charge)) * 20.0).floor();
        Shooting {
            damage: sum(|r| r.damage),
            knockback: sum(|r| r.knockback),
            burns: any(|r| r.ignite.is_some()),
            infinite: any(|r| r.keeps_arrows),
            projectiles: (1.0 + sum(|r| r.projectiles)).clamp(1.0, 64.0) as u8,
            spread: sum(|r| r.spread),
            piercing: sum(|r| r.piercing).clamp(0.0, 127.0) as u8,
            load_ticks: ticks.max(0.0) as u64,
            loyalty: sum(|r| r.loyalty).clamp(0.0, 127.0) as u8,
            riptide: riptide.map_or(0, |e| e.level),
            channeling: any(|r| r.channeling),
        }
    }
}

/// Whether an effect works only when an arrow is what hits.
pub(super) fn of_arrows(effect: &Value) -> bool {
    effect["requirements"]["predicate"]["minecraft:entity_type"] == "#minecraft:arrows"
}

/// Reads them from the effects of one enchantment's file.
pub(super) fn parse(path: &Path, effects: &Value) -> Result<Ranged, DataError> {
    // The value of an effect, whether it is in a list or alone.
    let value = |effect: &Value| -> Result<Option<Linear>, DataError> {
        if effect["value"].is_null() {
            return Ok(None);
        }
        super::parse::linear(path, &effect["value"]).map(Some)
    };
    let first = |key: &str| value(&effects[key][0]["effect"]);
    let arrows = |key: &str| {
        if of_arrows(&effects[key][0]) {
            first(key)
        } else {
            Ok(None)
        }
    };
    let spawned = &effects["minecraft:projectile_spawned"][0]["effect"];
    let ignite = match spawned["type"].as_str() {
        Some("minecraft:ignite") => Some(tools::number(path, &spawned["duration"])?),
        _ => None,
    };
    let struck = &effects["minecraft:post_attack"][0]["effect"]["effects"][0];
    Ok(Ranged {
        damage: arrows("minecraft:damage")?,
        knockback: arrows("minecraft:knockback")?,
        ignite,
        keeps_arrows: !effects["minecraft:ammo_use"].is_null(),
        projectiles: first("minecraft:projectile_count")?,
        spread: first("minecraft:projectile_spread")?,
        piercing: first("minecraft:projectile_piercing")?,
        charge: value(&effects["minecraft:crossbow_charge_time"])?,
        loyalty: first("minecraft:trident_return_acceleration")?,
        riptide: !effects["minecraft:trident_spin_attack_strength"].is_null(),
        channeling: struck["entity"] == "minecraft:lightning_bolt",
    })
}
