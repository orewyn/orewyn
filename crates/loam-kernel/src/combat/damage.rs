//! The damage pipeline: prepare a hit, let an event change its stages, apply it.

use super::data::CombatData;
use super::effect::Effect;
use super::living::Living;
use super::shield::ShieldBlock;
use super::source::{Cause, DamageTag, DamageType, Difficulty, Scaling, Source};
use super::stages::{DamageStages, Resolved};

const INVULNERABLE_TICKS: u32 = 20;

/// Where the victim stands, and its shield.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stance {
    /// Feet position.
    pub position: [f64; 3],
    /// Head yaw in degrees.
    pub head_yaw: f32,
    /// Ticks the shield has been raised, or `None`.
    pub raised_shield: Option<u32>,
}

/// A hit that was accepted but not yet applied. Dropping it cancels it.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingHit {
    /// The stages an event may change.
    pub stages: DamageStages,
    /// What the shield took, and what that costs.
    pub shield: Option<ShieldBlock>,
    source: Source,
    /// The damage the next hit during invulnerability must beat.
    last_hurt: f32,
    /// Not a top-up during invulnerability: resets it and knocks back.
    full: bool,
}

/// What an applied hit did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    /// The damage after each stage.
    pub resolved: Resolved,
    /// The entity died of this hit.
    pub died: bool,
    /// Apply the default knockback from the source position.
    pub knockback: bool,
    /// Food exhaustion for a player.
    pub exhaustion: f32,
    /// The hit counts: the attacker's extra knockback and sweep follow.
    pub success: bool,
}

impl Living {
    /// Decides whether a hit of `amount` happens, without changing anything.
    /// `None`: invulnerable, dead, fire resistant, or weaker than the hit
    /// that the entity is still invulnerable from.
    #[must_use]
    pub fn prepare(
        &self,
        data: &CombatData,
        source: Source,
        amount: f32,
        stance: &Stance,
        difficulty: Difficulty,
    ) -> Option<PendingHit> {
        let kind = data.damage_type(source.kind)?;
        let bypass = kind.has(DamageTag::BypassesInvulnerability);
        if self.is_dead() || (self.traits.invulnerable && !bypass) {
            return None;
        }
        let mut damage = self.scale(kind, source.cause, amount, difficulty)?;
        if kind.has(DamageTag::IsFire) && self.has(Effect::FireResistance) {
            return None;
        }
        damage = damage.max(0.0);
        let shield = ShieldBlock::resolve(kind, &source, damage, stance);
        damage -= shield.map_or(0.0, |s| s.blocked);
        if kind.has(DamageTag::IsFreezing) && self.traits.freeze_hurts_extra {
            damage *= 5.0;
        }
        if kind.has(DamageTag::DamagesHelmet) && self.equipment.helmet {
            damage *= 0.75;
        }
        if !damage.is_finite() {
            damage = f32::MAX;
        }
        let full = self.invulnerable_ticks <= INVULNERABLE_TICKS / 2
            || kind.has(DamageTag::BypassesCooldown);
        if !full && damage <= self.last_hurt {
            return None;
        }
        let entering = if full {
            damage
        } else {
            damage - self.last_hurt
        };
        Some(PendingHit {
            stages: self.stages(data, kind, &source, entering),
            shield,
            source,
            last_hurt: damage,
            full,
        })
    }

    /// Difficulty scaling and the zero-damage rule, both for players only.
    fn scale(
        &self,
        kind: &DamageType,
        cause: Cause,
        amount: f32,
        difficulty: Difficulty,
    ) -> Option<f32> {
        if !self.traits.player {
            return Some(amount);
        }
        let scales = match kind.scaling {
            Scaling::Never => false,
            Scaling::WhenCausedByLivingNonPlayer => cause == Cause::Mob,
            Scaling::Always => true,
        };
        let damage = match difficulty {
            Difficulty::Peaceful if scales => 0.0,
            Difficulty::Easy if scales => (amount / 2.0 + 1.0).min(amount),
            Difficulty::Hard if scales => amount * 3.0 / 2.0,
            _ => amount,
        };
        // ponytail: weapons in `#knocks_back_players_even_with_zero_damage` pass; add them with snowballs.
        (damage != 0.0).then_some(damage)
    }

    fn stages(
        &self,
        data: &CombatData,
        kind: &DamageType,
        source: &Source,
        damage: f32,
    ) -> DamageStages {
        let armored = !kind.has(DamageTag::BypassesArmor);
        let effects = !kind.has(DamageTag::BypassesEffects);
        let resisted = effects && !kind.has(DamageTag::BypassesResistance);
        let enchanted = effects && !kind.has(DamageTag::BypassesEnchantments);
        let worn = &self.equipment;
        let protection = worn
            .enchantments
            .iter()
            .map(|&e| data.enchantments.protection(e, kind));
        DamageStages {
            damage,
            armor: if armored {
                super::living::narrow(worn.armor.clamp(0.0, 30.0).floor())
            } else {
                0.0
            },
            toughness: if armored {
                super::living::narrow(worn.toughness.clamp(0.0, 20.0))
            } else {
                0.0
            },
            armor_effectiveness: source.armor_effectiveness,
            resistance: if resisted {
                self.effects.level(Effect::Resistance)
            } else {
                0
            },
            protection: if enchanted { protection.sum() } else { 0.0 },
            absorption: self.absorption,
        }
    }

    /// Applies a prepared hit: absorption, health, invulnerability, death.
    pub fn apply(&mut self, data: &CombatData, hit: &PendingHit) -> Outcome {
        let resolved = hit.stages.resolve();
        self.last_hurt = hit.last_hurt;
        if hit.full {
            self.invulnerable_ticks = INVULNERABLE_TICKS;
        }
        self.set_absorption(self.absorption - resolved.absorbed);
        self.health = (self.health - resolved.health).clamp(0.0, self.max_health());
        let kind = data.damage_type(hit.source.kind);
        let fully_blocked = hit.shield.is_some() && hit.last_hurt <= 0.0;
        let exhaustion = kind.map_or(0.0, |k| k.exhaustion);
        Outcome {
            resolved,
            died: self.is_dead(),
            knockback: hit.full
                && !fully_blocked
                && kind.is_some_and(|k| !k.has(DamageTag::NoKnockback)),
            exhaustion: if resolved.health > 0.0 && self.traits.player {
                exhaustion
            } else {
                0.0
            },
            success: hit.shield.is_none() || hit.last_hurt > 0.0,
        }
    }
}
