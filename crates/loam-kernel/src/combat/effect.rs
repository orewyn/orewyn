//! Status effects and how a new one combines with an active one.

/// The duration of an effect that never ends.
pub const INFINITE: i32 = -1;

/// A status effect that a combat, food or movement rule reads. Effects that
/// only change what a client sees carry no rule and are [`Effect::Cosmetic`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effect {
    /// Faster movement.
    Speed,
    /// Slower movement.
    Slowness,
    /// Faster attacks.
    Haste,
    /// Slower attacks.
    MiningFatigue,
    /// More attack damage.
    Strength,
    /// Heals at once, hurts the undead.
    InstantHealth,
    /// Hurts at once, heals the undead.
    InstantDamage,
    /// More safe fall distance.
    JumpBoost,
    /// Heals over time.
    Regeneration,
    /// Reduces damage.
    Resistance,
    /// Prevents fire damage.
    FireResistance,
    /// Adds exhaustion.
    Hunger,
    /// Less attack damage.
    Weakness,
    /// Damage over time that does not kill.
    Poison,
    /// Damage over time that kills.
    Wither,
    /// More maximum health.
    HealthBoost,
    /// Extra hit points that are lost first.
    Absorption,
    /// Feeds a player.
    Saturation,
    /// Stops critical hits and sprinting.
    Blindness,
    /// An effect with no server rule here, by its protocol ID.
    // ponytail: levitation and slow falling move entities; vanilla:physics gives them names when it reads them.
    Cosmetic(u16),
}

/// An active status effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectInstance {
    /// Which effect.
    pub effect: Effect,
    /// The level minus one.
    pub amplifier: u8,
    /// Ticks left, or [`INFINITE`].
    pub duration: i32,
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
            hidden: None,
        }
    }

    fn shorter_than(&self, other: &Self) -> bool {
        self.duration != INFINITE && (self.duration < other.duration || other.duration == INFINITE)
    }

    /// Takes over a new instance of the same effect by vanilla's rules.
    /// Returns whether the visible effect changed.
    pub fn combine(&mut self, new: Self) -> bool {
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

    /// Counts one tick down. Returns whether the effect goes on.
    pub(super) fn tick_down(&mut self) -> bool {
        self.count_down();
        if self.duration == 0
            && let Some(hidden) = self.hidden.take()
        {
            *self = *hidden;
        }
        self.duration == INFINITE || self.duration > 0
    }

    fn count_down(&mut self) {
        if let Some(hidden) = &mut self.hidden {
            hidden.count_down();
        }
        if self.duration > 0 {
            self.duration -= 1;
        }
    }
}

/// The active effects of an entity, ordered by [`Effect`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Effects(pub(super) Vec<EffectInstance>);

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

    /// All active effects.
    pub fn iter(&self) -> impl Iterator<Item = &EffectInstance> {
        self.0.iter()
    }
}
