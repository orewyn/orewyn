//! What effects do: per tick, at once, and on attributes.

use super::living::Living;
use crate::model::{Effect, EffectChange, EffectInstance, Effects, INFINITE};

/// An attribute that an effect changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribute {
    /// Blocks per tick (speed, slowness).
    MovementSpeed,
    /// Attacks per second (haste, mining fatigue).
    AttackSpeed,
    /// Hit points per attack (strength, weakness).
    AttackDamage,
    /// Blocks fallen without damage (jump boost).
    SafeFallDistance,
    /// Maximum health (health boost).
    MaxHealth,
    /// Maximum absorption (absorption).
    MaxAbsorption,
}

/// What an effect tick asks for. Damage goes through the damage pipeline so
/// an event can change it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EffectAction {
    /// Heal by this many hit points.
    Heal(f32),
    /// Magic damage.
    Magic(f32),
    /// Wither damage.
    Wither(f32),
    /// Food exhaustion, for players.
    Exhaust(f32),
    /// Eat this many food points with saturation modifier 1, for players.
    Feed(u32),
}

/// What the active effects make of an attribute.
pub(crate) trait Modify {
    /// The attribute value after the active effects: additions first, then
    /// the multipliers of the total.
    fn modify(&self, attribute: Attribute, base: f64) -> f64;
}

impl Modify for Effects {
    fn modify(&self, attribute: Attribute, base: f64) -> f64 {
        let (mut added, mut factor) = (base, 1.0);
        for e in &self.0 {
            let level = f64::from(e.amplifier) + 1.0;
            let (add, multiply) = match (attribute, e.effect) {
                (Attribute::MovementSpeed, Effect::Speed) => (0.0, f64::from(0.2_f32)),
                (Attribute::MovementSpeed, Effect::Slowness) => (0.0, f64::from(-0.15_f32)),
                (Attribute::AttackSpeed, Effect::Haste) => (0.0, f64::from(0.1_f32)),
                (Attribute::AttackSpeed, Effect::MiningFatigue) => (0.0, f64::from(-0.1_f32)),
                (Attribute::AttackDamage, Effect::Strength) => (3.0, 0.0),
                (Attribute::AttackDamage, Effect::Weakness) => (-4.0, 0.0),
                (Attribute::SafeFallDistance, Effect::JumpBoost) => (1.0, 0.0),
                (Attribute::MaxHealth, Effect::HealthBoost)
                | (Attribute::MaxAbsorption, Effect::Absorption) => (4.0, 0.0),
                _ => (0.0, 0.0),
            };
            added += add * level;
            factor *= 1.0 + multiply * level;
        }
        added * factor
    }
}

/// Counts one tick down. Returns whether the effect goes on.
fn tick_down(effect: &mut EffectInstance) -> bool {
    count_down(effect);
    if effect.duration == 0
        && let Some(hidden) = effect.hidden.take()
    {
        *effect = *hidden;
    }
    effect.duration == INFINITE || effect.duration > 0
}

fn count_down(effect: &mut EffectInstance) {
    if let Some(hidden) = &mut effect.hidden {
        count_down(hidden);
    }
    if effect.duration > 0 {
        effect.duration -= 1;
    }
}

/// What the effect does in the tick where it has `count` ticks left.
fn due(effect: Effect, amplifier: u8, count: i32, living: &Living) -> Option<EffectAction> {
    // Java shifts an int by the amplifier modulo 32.
    let every = |base: i32| {
        let interval = base.wrapping_shr(u32::from(amplifier));
        interval == 0 || count % interval == 0
    };
    match effect {
        Effect::Regeneration if every(50) && living.health < living.max_health() => {
            Some(EffectAction::Heal(1.0))
        }
        Effect::Poison if every(25) && living.health > 1.0 => Some(EffectAction::Magic(1.0)),
        Effect::Wither if every(40) => Some(EffectAction::Wither(1.0)),
        Effect::Hunger => {
            let level = f32::from(amplifier) + 1.0;
            Some(EffectAction::Exhaust(0.005 * level))
        }
        Effect::InstantHealth | Effect::InstantDamage | Effect::Saturation if count >= 1 => {
            Some(instant(effect, amplifier, None, living))
        }
        _ => None,
    }
}

/// An instant effect. `scale` is the distance factor of a splash or lingering
/// potion; `None` is a drunk potion or an active effect.
fn instant(effect: Effect, amplifier: u8, scale: Option<f64>, living: &Living) -> EffectAction {
    if effect == Effect::Saturation {
        return EffectAction::Feed(u32::from(amplifier) + 1);
    }
    let harm = effect == Effect::InstantDamage;
    let heals = harm == living.traits.inverted_heal_and_harm;
    let base: i32 = if heals { 4 } else { 6 };
    let points = base.wrapping_shl(u32::from(amplifier)).max(0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "Java: (int)(scale * (base << amplifier) + 0.5), then a float"
    )]
    let amount = match scale {
        Some(scale) => (scale * f64::from(points) + 0.5) as i32 as f32,
        None => points as f32,
    };
    if heals {
        EffectAction::Heal(amount)
    } else {
        EffectAction::Magic(amount)
    }
}

impl Living {
    /// What an instant effect does when it is drunk (`scale` `None`) or
    /// splashed (`scale` is the distance factor, 0 to 1).
    #[must_use]
    pub fn instant_effect(
        &self,
        effect: Effect,
        amplifier: u8,
        scale: Option<f64>,
    ) -> Option<EffectAction> {
        matches!(
            effect,
            Effect::InstantHealth | Effect::InstantDamage | Effect::Saturation
        )
        .then(|| instant(effect, amplifier, scale, self))
    }

    /// Adds an effect. Absorption fills its hit points each time.
    pub fn add_effect(&mut self, new: EffectInstance) -> bool {
        let (effect, amplifier) = (new.effect, new.amplifier);
        let changed = self.effects.add(new);
        if effect == Effect::Absorption {
            let amount = 4.0 * (f32::from(amplifier) + 1.0);
            self.set_absorption(self.absorption.max(amount));
        }
        changed
    }

    /// Gives or takes an effect. Says whether the effects changed.
    pub fn change_effects(&mut self, change: EffectChange) -> bool {
        match change {
            EffectChange::Give(new) => self.add_effect(new),
            EffectChange::Take(effect) => self.remove_effect(effect),
        }
    }

    /// Removes an effect and clamps what depended on it.
    pub fn remove_effect(&mut self, effect: Effect) -> bool {
        let removed = self.effects.remove(effect);
        self.clamp_to_maxima();
        removed
    }

    /// Runs one tick of every effect. `entity_age` times the effects that
    /// never end. `act` gets each action in turn and applies it, so a later
    /// effect sees the health an earlier one left.
    pub fn tick_effects(&mut self, entity_age: i32, act: &mut impl FnMut(&mut Self, EffectAction)) {
        let mut index = 0;
        while let Some(e) = self.effects.0.get(index) {
            let (effect, amplifier, duration) = (e.effect, e.amplifier, e.duration);
            let count = if duration == INFINITE {
                entity_age
            } else {
                duration
            };
            // Vanilla drops absorption once its hit points are gone.
            let spent = effect == Effect::Absorption && self.absorption <= 0.0;
            if !spent && let Some(action) = due(effect, amplifier, count, self) {
                act(self, action);
            }
            // `act` may have changed the list (death clears it).
            match self.effects.0.get_mut(index) {
                Some(e) if e.effect == effect => {
                    if !spent && tick_down(e) {
                        index += 1;
                    } else {
                        self.effects.0.remove(index);
                    }
                }
                _ => return,
            }
        }
        self.clamp_to_maxima();
    }
}
