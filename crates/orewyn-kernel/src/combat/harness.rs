//! The table-driven combat test harness: attacker, weapon, armour, effects,
//! expected damage. Mob milestones and enchantments add rows, not code.
//!
//! ```
//! # use orewyn_kernel::combat::harness::Case;
//! let case = Case {
//!     weapon: Some("iron_sword"),
//!     armor: &["diamond_chestplate"],
//!     ..Case::default()
//! };
//! ```

use super::attack::{AttackState, swing};
use super::damage::{Outcome, Stance};
use super::data::CombatData;
use super::enchant::Enchantment;
use super::items::{armor, weapon};
use super::living::{Living, Traits};
use super::source::{Cause, Difficulty, Source};
use crate::model::{Effect, EffectInstance};

/// How the damage comes about.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Blow {
    /// A melee attack by a player, or a mob with this attack damage.
    Melee,
    /// This damage type and amount, caused by nobody.
    Raw(&'static str, f32),
}

/// One row of a combat table. The default is a player that hits a player with
/// a bare hand, at full cooldown, standing, on normal.
#[derive(Debug, Clone, Copy)]
pub struct Case<'a> {
    /// The kind of blow.
    pub blow: Blow,
    /// Attack damage of a mob attacker; `None` is a player.
    pub mob_damage: Option<f64>,
    /// The held weapon.
    pub weapon: Option<&'a str>,
    /// Its enchantments.
    pub weapon_enchantments: &'a [Enchantment],
    /// Effects of the attacker: effect and amplifier.
    pub attacker_effects: &'a [(Effect, u8)],
    /// Ticks since the last attack.
    pub ticks_since_attack: u32,
    /// The attacker is falling.
    pub falling: bool,
    /// The attacker is sprinting.
    pub sprinting: bool,
    /// Armour item IDs of the target.
    pub armor: &'a [&'a str],
    /// Enchantments on the armour.
    pub armor_enchantments: &'a [Enchantment],
    /// Effects of the target.
    pub target_effects: &'a [(Effect, u8)],
    /// The target's entity traits.
    pub target: Traits,
    /// The difficulty.
    pub difficulty: Difficulty,
}

impl Default for Case<'_> {
    fn default() -> Self {
        Self {
            blow: Blow::Melee,
            mob_damage: None,
            weapon: None,
            weapon_enchantments: &[],
            attacker_effects: &[],
            ticks_since_attack: 100,
            falling: false,
            sprinting: false,
            armor: &[],
            armor_enchantments: &[],
            target_effects: &[],
            target: Traits {
                player: true,
                ..Traits::default()
            },
            difficulty: Difficulty::Normal,
        }
    }
}

impl Case<'_> {
    /// The target of the row, with 20 health.
    ///
    /// # Errors
    ///
    /// An armour ID that is not armour.
    pub fn defender(&self) -> Result<Living, String> {
        let mut living = Living::new(20.0, self.target);
        let worn = &mut living.equipment;
        for id in self.armor {
            let piece = armor(id).ok_or_else(|| format!("not armour: {id}"))?;
            worn.armor += f64::from(piece.armor);
            worn.toughness += f64::from(piece.toughness);
            worn.knockback_resistance += f64::from(piece.knockback_resistance);
            worn.helmet |= id.ends_with("helmet");
        }
        worn.enchantments.extend_from_slice(self.armor_enchantments);
        give(&mut living, self.target_effects);
        Ok(living)
    }

    /// Runs the row against a fresh target. `None`: the target was not hit.
    ///
    /// # Errors
    ///
    /// An unknown item or damage type.
    pub fn run(&self, data: &CombatData) -> Result<Option<Outcome>, String> {
        let mut target = self.defender()?;
        let Some((source, amount)) = self.blow(data, &target)? else {
            return Ok(None);
        };
        let hit = target.prepare(data, source, amount, &Stance::default(), self.difficulty);
        Ok(hit.map(|hit| target.apply(data, &hit)))
    }

    fn blow(&self, data: &CombatData, target: &Living) -> Result<Option<(Source, f32)>, String> {
        let kind = |id: &str| data.kind(id).ok_or_else(|| format!("no damage type {id}"));
        if let Blow::Raw(id, amount) = self.blow {
            return Ok(Some((Source::environment(kind(id)?), amount)));
        }
        let held = self
            .weapon
            .map(|id| weapon(id).ok_or_else(|| format!("not a weapon: {id}")))
            .transpose()?;
        let mob = self.mob_damage.is_some();
        let mut attacker = Living::new(
            20.0,
            Traits {
                player: !mob,
                ..Traits::default()
            },
        );
        give(&mut attacker, self.attacker_effects);
        let state = AttackState {
            attacker: &attacker,
            base_damage: self.mob_damage.unwrap_or(1.0),
            base_knockback: 0.0,
            weapon: held.as_ref(),
            enchantments: self.weapon_enchantments,
            ticks_since_reset: if mob {
                u32::MAX
            } else {
                self.ticks_since_attack
            },
            sprinting: self.sprinting,
            on_ground: !self.falling,
            fall_distance: if self.falling { 1.0 } else { 0.0 },
            climbing: false,
            in_water: false,
            riding: false,
            horizontal_speed_sq: 0.0,
            movement_speed: 0.1,
            changes: &[],
        };
        let cause = if mob { Cause::Mob } else { Cause::Player };
        let id = if mob { "mob_attack" } else { "player_attack" };
        let source = Source::melee(kind(id)?, cause, [1.0, 0.0, 0.0]);
        Ok(swing(data, &state, target).map(|s| {
            let source = Source {
                armor_effectiveness: s.armor_effectiveness,
                disable_blocking_seconds: s.disable_blocking_seconds,
                ..source
            };
            (source, s.damage)
        }))
    }
}

/// Runs a table of (name, row, expected health lost) and describes each row
/// that differs; empty means the table passes. A row that does not hit loses 0.
#[must_use]
pub fn check(data: &CombatData, rows: &[(&str, Case<'_>, f32)]) -> Vec<String> {
    rows.iter()
        .filter_map(|(name, case, expected)| match case.run(data) {
            Ok(outcome) => {
                let lost = outcome.map_or(0.0, |o| o.resolved.health);
                ((lost - expected).abs() >= 1.0e-4).then(|| format!("{name}: {lost} != {expected}"))
            }
            Err(error) => Some(format!("{name}: {error}")),
        })
        .collect()
}

fn give(living: &mut Living, effects: &[(Effect, u8)]) {
    for &(effect, amplifier) in effects {
        living.add_effect(EffectInstance::new(effect, amplifier, 600));
    }
}
