//! What plugins read and change about a player's body
//! ([ADR-0340](../../../../docs/adr/ADR-0340-plugins-change-the-player-s-body.md)).

use std::collections::BTreeMap;
use uuid::Uuid;

use super::{AttributeModifier, Effect, EffectInstance};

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
    /// The item groups on cooldown, with the ticks that each has left.
    pub cooldowns: Vec<(String, u32)>,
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
            cooldowns: Vec::new(),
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
    /// Gives an effect, from the player or mob with the UUID if one is named.
    AddEffect(EffectInstance, Option<Uuid>),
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
    /// Puts an item group on cooldown for some ticks; 0 ends it.
    Cooldown(String, u32),
}
