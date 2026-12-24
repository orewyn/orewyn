//! A player's health, food, experience, status effects, attributes and
//! velocity. Needs `host:players/state` to read and `host:players/change` to
//! change.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn refresh(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let max = ctx.vitals(player)?.max_health;
//!     ctx.set_health(player, max)?;
//!     ctx.add_effect(player, "speed", 0, 200, false)?;
//!     ctx.set_velocity(player, [0.0, 1.0, 0.0])
//! }
//! # let _ = refresh;
//! ```

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Display;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::players::{change, state};

/// How a player's body is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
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
    /// The part of the next level, 0 to below 1.
    pub progress: f32,
    /// All experience points ever collected.
    pub total_experience: u32,
}

/// A status effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusEffect {
    /// Its name without `minecraft:`, such as `speed`.
    pub name: String,
    /// The level minus one.
    pub amplifier: u8,
    /// Ticks left, or -1 for one that never ends.
    pub duration: i32,
}

fn vitals_of(text: &str) -> Vitals {
    let mut v = Vitals::default();
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        let number = value.parse().unwrap_or_default();
        match key {
            "health" => v.health = number,
            "max-health" => v.max_health = number,
            "absorption" => v.absorption = number,
            "food" => v.food = value.parse().unwrap_or_default(),
            "saturation" => v.saturation = number,
            "level" => v.level = value.parse().unwrap_or_default(),
            "progress" => v.progress = number,
            "total" => v.total_experience = value.parse().unwrap_or_default(),
            _ => {}
        }
    }
    v
}

fn effect_of(line: &str) -> Option<StatusEffect> {
    let mut words = line.split(' ');
    Some(StatusEffect {
        name: words.next()?.into(),
        amplifier: words.next()?.parse().ok()?,
        duration: words.next()?.parse().ok()?,
    })
}

fn set_vital(player: PlayerHandle, key: &str, value: impl Display) -> Result<(), Error> {
    let line = format!("{key}={value}");
    Ok(change::set_vitals(player.to_wit(), &line)?)
}

impl Ctx {
    /// A player's health, food and experience, as the last tick left them.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn vitals(&self, player: PlayerHandle) -> Result<Vitals, Error> {
        Ok(vitals_of(&state::vitals(player.to_wit())?))
    }

    /// Sets hit points; 0 kills, and more than the maximum gives the maximum.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the value is negative.
    pub fn set_health(&mut self, player: PlayerHandle, health: f32) -> Result<(), Error> {
        set_vital(player, "health", health)
    }

    /// Sets the food, 0 to 20.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the value is out of range.
    pub fn set_food(&mut self, player: PlayerHandle, food: u32) -> Result<(), Error> {
        set_vital(player, "food", food)
    }

    /// Sets the saturation, at most the food.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the value is negative.
    pub fn set_saturation(&mut self, player: PlayerHandle, saturation: f32) -> Result<(), Error> {
        set_vital(player, "saturation", saturation)
    }

    /// Sets the experience level.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn set_level(&mut self, player: PlayerHandle, level: u32) -> Result<(), Error> {
        set_vital(player, "level", level)
    }

    /// Sets the part of the next level, 0 to below 1.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the value is out of range.
    pub fn set_progress(&mut self, player: PlayerHandle, progress: f32) -> Result<(), Error> {
        set_vital(player, "progress", progress)
    }

    /// Gives experience points.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn give_experience(&mut self, player: PlayerHandle, points: u32) -> Result<(), Error> {
        Ok(change::give_experience(player.to_wit(), points)?)
    }

    /// A player's status effects.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn effects(&self, player: PlayerHandle) -> Result<Vec<StatusEffect>, Error> {
        let lines = state::effects(player.to_wit())?;
        Ok(lines.lines().filter_map(effect_of).collect())
    }

    /// Gives a status effect. `duration` is in ticks, or -1 for one that
    /// never ends.
    ///
    /// # Errors
    ///
    /// When the handle is stale, there is no such effect or the duration is 0.
    pub fn add_effect(
        &mut self,
        player: PlayerHandle,
        effect: &str,
        amplifier: u8,
        duration: i32,
        particles: bool,
    ) -> Result<(), Error> {
        let (player, amplifier) = (player.to_wit(), u32::from(amplifier));
        Ok(change::add_effect(
            player, effect, amplifier, duration, particles,
        )?)
    }

    /// Takes a status effect away.
    ///
    /// # Errors
    ///
    /// When the handle is stale or there is no such effect.
    pub fn remove_effect(&mut self, player: PlayerHandle, effect: &str) -> Result<(), Error> {
        Ok(change::remove_effect(player.to_wit(), effect)?)
    }

    /// Takes every status effect away.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn clear_effects(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(change::clear_effects(player.to_wit())?)
    }

    /// The base value of an attribute, such as `movement_speed`.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the attribute is none that can be set.
    pub fn attribute(&self, player: PlayerHandle, name: &str) -> Result<f64, Error> {
        let value = state::attribute(player.to_wit(), name)?;
        value.parse().map_err(|_| Error::from(value))
    }

    /// Sets the base value of an attribute until it is reset or the player
    /// leaves.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the attribute is none that can be set or the
    /// value is out of its range.
    pub fn set_attribute(
        &mut self,
        player: PlayerHandle,
        name: &str,
        value: f64,
    ) -> Result<(), Error> {
        let value = format!("{value}");
        Ok(change::set_attribute(player.to_wit(), name, &value)?)
    }

    /// Gives an attribute its vanilla base value again.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the attribute is none that can be set.
    pub fn reset_attribute(&mut self, player: PlayerHandle, name: &str) -> Result<(), Error> {
        Ok(change::reset_attribute(player.to_wit(), name)?)
    }

    /// Launches a player with `[x, y, z]` blocks per tick, each from -3.9 to
    /// 3.9.
    ///
    /// # Errors
    ///
    /// When the handle is stale or a value is out of range.
    pub fn set_velocity(&mut self, player: PlayerHandle, [x, y, z]: [f64; 3]) -> Result<(), Error> {
        let velocity = format!("{x} {y} {z}");
        Ok(change::set_velocity(player.to_wit(), &velocity)?)
    }
}
