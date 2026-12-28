//! What plugins read and change about a player's body
//! ([ADR-0340](../../../../docs/adr/ADR-0340-plugins-change-the-player-s-body.md)).

use std::collections::BTreeMap;

use super::{AttributeModifier, Effect, EffectInstance};

/// An attribute whose base value a plugin may set.
#[derive(Debug, Clone, Copy)]
pub struct Settable {
    /// Its name, without `minecraft:`.
    pub name: &'static str,
    /// The base value of a player.
    pub base: f64,
    /// The least and most that vanilla allows.
    pub range: (f64, f64),
}

const fn settable(name: &'static str, base: f64, range: (f64, f64)) -> Settable {
    Settable { name, base, range }
}

/// The attributes a plugin may set. The client moves by all of them; the
/// server also counts hit points by `max_health`.
pub const SETTABLE: [Settable; 8] = [
    settable("max_health", 20.0, (1.0, 1024.0)),
    settable("movement_speed", 0.1_f32 as f64, (0.0, 1024.0)),
    settable("sneaking_speed", 0.3, (0.0, 1.0)),
    settable("movement_efficiency", 0.0, (0.0, 1.0)),
    settable("water_movement_efficiency", 0.0, (0.0, 1.0)),
    settable("jump_strength", 0.42_f32 as f64, (0.0, 32.0)),
    settable("gravity", 0.08, (-1.0, 1.0)),
    settable("step_height", 0.6, (0.0, 10.0)),
];

impl Settable {
    /// The attribute with this name, with or without `minecraft:`.
    #[must_use]
    pub fn named(name: &str) -> Option<&'static Self> {
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        SETTABLE.iter().find(|a| a.name == name)
    }

    /// `base` with `modifiers`, held within the range.
    #[must_use]
    pub fn total(&self, base: f64, modifiers: &[AttributeModifier]) -> f64 {
        let (least, most) = self.range;
        super::status_effect::total(base, modifiers).clamp(least, most)
    }
}

/// The most modifiers that plugins keep on one attribute.
const MOST_MODIFIERS: usize = 64;

/// The modifiers that plugins put on the attributes of one player or mob.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Modifiers(BTreeMap<&'static str, Vec<AttributeModifier>>);

impl Modifiers {
    /// Adds `modifier`, replacing the one with its ID. One that is new on a full
    /// attribute is dropped.
    pub fn add(&mut self, attribute: &'static str, modifier: AttributeModifier) {
        let all = self.0.entry(attribute).or_default();
        if let Some(old) = all.iter_mut().find(|m| m.id == modifier.id) {
            *old = modifier;
        } else if all.len() < MOST_MODIFIERS {
            all.push(modifier);
        }
    }

    /// Takes the modifier with `id` off, if there is one.
    pub fn remove(&mut self, attribute: &str, id: &str) {
        if let Some(all) = self.0.get_mut(attribute) {
            all.retain(|m| m.id != id);
        }
    }

    /// The modifiers of `attribute`, in the order they were added.
    #[must_use]
    pub fn of(&self, attribute: &str) -> &[AttributeModifier] {
        self.0.get(attribute).map_or(&[], Vec::as_slice)
    }
}

/// The attributes of one player or mob, as plugins read them by UUID.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AttributesRead {
    /// The base values that are known, in the order of [`SETTABLE`].
    bases: [Option<f64>; SETTABLE.len()],
    /// The modifiers that plugins added.
    pub modifiers: Modifiers,
}

impl AttributesRead {
    /// With the base value that `base` knows of each attribute.
    pub fn new(modifiers: Modifiers, mut base: impl FnMut(&Settable) -> Option<f64>) -> Self {
        let bases = std::array::from_fn(|i| SETTABLE.get(i).and_then(&mut base));
        Self { bases, modifiers }
    }

    /// The base value of `attribute`, if it is known.
    #[must_use]
    pub fn base(&self, attribute: &Settable) -> Option<f64> {
        let mut all = SETTABLE.iter().zip(self.bases);
        all.find(|(a, _)| a.name == attribute.name)?.1
    }
}

/// The fastest launch along one axis, in blocks per tick. Three of them stay
/// below what movement validation takes for too quick.
pub const MAX_VELOCITY: f64 = 3.9;

/// A player's body as plugins read it.
#[derive(Debug, Clone, PartialEq)]
pub struct Vitals {
    /// Hit points.
    pub health: f32,
    /// The most hit points.
    pub max_health: f32,
    /// Hit points that are lost before health.
    pub absorption: f32,
    /// Food, 0 to 20.
    pub food: u32,
    /// Saturation.
    pub saturation: f32,
    /// The experience level.
    pub level: u32,
    /// The part of the next level.
    pub progress: f32,
    /// All experience points ever collected.
    pub total: u32,
    /// The status effects: which, amplifier and ticks left.
    pub effects: Vec<(Effect, u8, i32)>,
    /// The attribute base values that plugins set.
    pub bases: BTreeMap<&'static str, f64>,
    /// The attribute modifiers that plugins added.
    pub modifiers: Modifiers,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            health: 20.0,
            max_health: 20.0,
            absorption: 0.0,
            food: 20,
            saturation: 5.0,
            level: 0,
            progress: 0.0,
            total: 0,
            effects: Vec::new(),
            bases: BTreeMap::new(),
            modifiers: Modifiers::default(),
        }
    }
}

/// A change of a player's body, as a plugin asked for it.
#[derive(Debug, Clone, PartialEq)]
pub enum BodyChange {
    /// Sets what is given.
    Vitals {
        /// Hit points; 0 kills.
        health: Option<f32>,
        /// Food.
        food: Option<u32>,
        /// Saturation.
        saturation: Option<f32>,
        /// The experience level.
        level: Option<u32>,
        /// The part of the next level.
        progress: Option<f32>,
    },
    /// Hurts by an amount of a damage type, named without `minecraft:`.
    Damage(String, f32),
    /// Gains experience, or with a negative amount loses it.
    Experience {
        /// Positive is a gain.
        amount: i64,
        /// Whether `amount` counts whole levels rather than points.
        levels: bool,
    },
    /// Gives an effect.
    AddEffect(EffectInstance),
    /// Takes an effect.
    RemoveEffect(Effect),
    /// Takes every effect.
    ClearEffects,
    /// Sets an attribute's base value; `None` is the vanilla one.
    Attribute(&'static str, Option<f64>),
    /// Adds a modifier to an attribute, replacing the one with its ID.
    AddModifier(&'static str, AttributeModifier),
    /// Takes the modifier with this ID off an attribute.
    RemoveModifier(&'static str, String),
    /// Replaces the velocity.
    Velocity([f64; 3]),
}
