//! The active effects of an entity and how a new one combines with one of them.

use serde::{Deserialize, Serialize};

use super::Effect;

/// The duration of an effect that never ends.
pub const INFINITE: i32 = -1;

/// A change of the status effects of a living entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectChange {
    /// Gets an effect, combined with one that it has as vanilla combines them.
    Give(EffectInstance),
    /// Loses an effect.
    Take(Effect),
}

/// An active status effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectInstance {
    /// Which effect.
    pub effect: Effect,
    /// The level minus one.
    pub amplifier: u8,
    /// Ticks left, or [`INFINITE`].
    pub duration: i32,
    /// From a beacon or conduit: fainter particles.
    pub ambient: bool,
    /// Whether it shows particles.
    pub particles: bool,
    /// Whether the client shows its icon.
    pub icon: bool,
    /// A weaker, longer effect that returns when this one ends.
    pub hidden: Option<Box<EffectInstance>>,
}

impl EffectInstance {
    /// An effect of `duration` ticks.
    #[must_use]
    pub fn new(effect: Effect, amplifier: u8, duration: i32) -> Self {
        Self {
            effect,
            amplifier,
            duration,
            ambient: false,
            particles: true,
            icon: true,
            hidden: None,
        }
    }

    fn shorter_than(&self, other: &Self) -> bool {
        self.duration != INFINITE && (self.duration < other.duration || other.duration == INFINITE)
    }

    /// Takes over a new instance of the same effect by vanilla's rules.
    /// Returns whether the visible effect changed.
    pub fn combine(&mut self, new: Self) -> bool {
        let (ambient, particles, icon) = (new.ambient, new.particles, new.icon);
        let mut changed = self.combine_strength(new);
        if (!ambient && self.ambient) || changed {
            changed |= self.ambient != ambient;
            self.ambient = ambient;
        }
        changed |= (self.particles, self.icon) != (particles, icon);
        (self.particles, self.icon) = (particles, icon);
        changed
    }

    fn combine_strength(&mut self, new: Self) -> bool {
        if new.amplifier > self.amplifier {
            if new.shorter_than(self) {
                let previous = self.hidden.take();
                let mut kept = self.clone();
                kept.hidden = previous;
                self.hidden = Some(Box::new(kept));
            }
            self.amplifier = new.amplifier;
            self.duration = new.duration;
            return true;
        }
        if self.shorter_than(&new) {
            if new.amplifier == self.amplifier {
                self.duration = new.duration;
                return true;
            }
            match &mut self.hidden {
                Some(hidden) => {
                    hidden.combine(new);
                }
                None => self.hidden = Some(Box::new(new)),
            }
        }
        false
    }
}

/// The active effects of an entity, ordered by [`Effect`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Effects(
    /// The effects, one of a kind, in the order of [`Effect`].
    pub Vec<EffectInstance>,
);

impl Effects {
    /// Adds an effect or combines it with the active one.
    pub fn add(&mut self, new: EffectInstance) -> bool {
        match self.0.binary_search_by_key(&new.effect, |e| e.effect) {
            Ok(index) => self.0.get_mut(index).is_some_and(|e| e.combine(new)),
            Err(index) => {
                self.0.insert(index, new);
                true
            }
        }
    }

    /// Removes an effect.
    pub fn remove(&mut self, effect: Effect) -> bool {
        let before = self.0.len();
        self.0.retain(|e| e.effect != effect);
        self.0.len() != before
    }

    /// Removes every effect (milk, death).
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The active instance.
    #[must_use]
    pub fn get(&self, effect: Effect) -> Option<&EffectInstance> {
        self.0.iter().find(|e| e.effect == effect)
    }

    /// The level (amplifier plus one), or 0 when not active.
    #[must_use]
    pub fn level(&self, effect: Effect) -> u32 {
        self.get(effect).map_or(0, |e| u32::from(e.amplifier) + 1)
    }

    /// Whether no effect is active.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// All active effects.
    pub fn iter(&self) -> impl Iterator<Item = &EffectInstance> {
        self.0.iter()
    }
}
