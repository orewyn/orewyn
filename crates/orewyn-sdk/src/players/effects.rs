//! A player's status effects.

use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::players::{change, state};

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

fn effect_of(line: &str) -> Option<StatusEffect> {
    let mut words = line.split(' ');
    Some(StatusEffect {
        name: words.next()?.into(),
        amplifier: words.next()?.parse().ok()?,
        duration: words.next()?.parse().ok()?,
    })
}

impl Ctx {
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
}
