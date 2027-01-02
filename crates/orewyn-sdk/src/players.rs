//! A player's health, food, experience, status effects, attributes and
//! velocity. Needs `host:players/state` to read and `host:players/change` to
//! change. [`Ctx::players`] lists who is online, [`Ctx::set_nickname`] renames one
//! and [`Ctx::set_skin`] gives one another skin.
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

mod attributes;
mod cooldowns;
mod effects;
mod fishing;
mod nickname;
mod online;
mod post_effects;
mod rest;
mod skin;
mod waypoint;

pub use attributes::{AttributeModifier, ModifierOperation};
pub use effects::StatusEffect;
pub use fishing::FishingLine;
pub use online::OnlinePlayer;
pub use rest::RespawnPoint;
pub use waypoint::Waypoint;

use crate::ctx::Ctx;
use crate::error::Error;
use alloc::string::String;
use alloc::vec::Vec;

use crate::Vec3;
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

impl Ctx {
    /// Every player who is online, in any world. Needs `host:players/state`.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn online_players(&self) -> Result<Vec<PlayerHandle>, Error> {
        Ok(crate::handles::players_in(&state::online()?).collect())
    }

    /// The name of a player who is online, such as of the target of a command. Needs
    /// `host:players/state`.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn player_name(&self, player: PlayerHandle) -> Result<String, Error> {
        Ok(state::name(player.to_wit())?)
    }

    /// A player's health, food and experience, as the last tick left them.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn vitals(&self, player: PlayerHandle) -> Result<Vitals, Error> {
        let v = state::vitals(player.to_wit())?;
        Ok(Vitals {
            health: v.health,
            max_health: v.max_health,
            absorption: v.absorption,
            food: v.food,
            saturation: v.saturation,
            level: v.level,
            progress: v.progress,
            total_experience: v.total,
        })
    }

    /// Sets hit points. 0 kills, and more than the maximum gives the maximum.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the value is negative.
    pub fn set_health(&mut self, player: PlayerHandle, health: f32) -> Result<(), Error> {
        Ok(change::set_health(player.to_wit(), health)?)
    }

    /// Sets the food, 0 to 20.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the value is out of range.
    pub fn set_food(&mut self, player: PlayerHandle, food: u32) -> Result<(), Error> {
        Ok(change::set_food(player.to_wit(), food)?)
    }

    /// Sets the saturation, at most the food.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the value is negative.
    pub fn set_saturation(&mut self, player: PlayerHandle, saturation: f32) -> Result<(), Error> {
        Ok(change::set_saturation(player.to_wit(), saturation)?)
    }

    /// Sets the experience level.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn set_level(&mut self, player: PlayerHandle, level: u32) -> Result<(), Error> {
        Ok(change::set_level(player.to_wit(), level)?)
    }

    /// Sets the part of the next level, 0 to below 1.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the value is out of range.
    pub fn set_progress(&mut self, player: PlayerHandle, progress: f32) -> Result<(), Error> {
        Ok(change::set_progress(player.to_wit(), progress)?)
    }

    /// Gives experience points.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn give_experience(&mut self, player: PlayerHandle, points: u32) -> Result<(), Error> {
        Ok(change::give_experience(player.to_wit(), points)?)
    }

    /// Adds `amount` experience points, or with `levels` whole levels. A negative
    /// amount takes them, as in `/experience add`. Taken points leave the total too,
    /// and taking more levels than there are empties the bar. Changes of one tick add up.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn add_experience(
        &mut self,
        player: PlayerHandle,
        amount: i32,
        levels: bool,
    ) -> Result<(), Error> {
        Ok(change::add_experience(player.to_wit(), amount, levels)?)
    }

    /// The base value of an attribute, such as `movement_speed`.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the game has no such attribute.
    pub fn attribute(&self, player: PlayerHandle, name: &str) -> Result<f64, Error> {
        Ok(state::attribute(player.to_wit(), name)?)
    }

    /// Sets the base value of an attribute until it is reset. It is saved with the
    /// player.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the game has no such attribute or the
    /// value is out of its range.
    pub fn set_attribute(
        &mut self,
        player: PlayerHandle,
        name: &str,
        value: f64,
    ) -> Result<(), Error> {
        Ok(change::set_attribute(player.to_wit(), name, value)?)
    }

    /// Gives an attribute its vanilla base value again.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the game has no such attribute.
    pub fn reset_attribute(&mut self, player: PlayerHandle, name: &str) -> Result<(), Error> {
        Ok(change::reset_attribute(player.to_wit(), name)?)
    }

    /// Hurts a player by `amount` of a damage type such as `starve`, as any hurt does. Armour
    /// and effects lower it, and `orewyn:player/damage` can change or cancel it.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the amount is not above 0 and at most 1024.
    pub fn damage_player(
        &mut self,
        player: PlayerHandle,
        kind: &str,
        amount: f32,
    ) -> Result<(), Error> {
        Ok(change::damage(player.to_wit(), kind, amount)?)
    }

    /// Launches a player at `velocity`, in blocks per tick, each part from -3.9
    /// to 3.9.
    ///
    /// # Errors
    ///
    /// When the handle is stale or a value is out of range.
    pub fn set_velocity(
        &mut self,
        player: PlayerHandle,
        velocity: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = velocity.into();
        Ok(change::set_velocity(player.to_wit(), x, y, z)?)
    }
}
