//! A player's status effects.

use alloc::string::ToString;
use alloc::vec::Vec;

pub use orewyn_shared::world::StatusEffect;

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::players::{change, state};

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

    /// As [`Self::add_effect`], from the player or mob whose UUID is `source`. The
    /// advancement trigger `effects_changed` sees it, so a `source` condition can match.
    /// A `source` that no player or mob has is none.
    ///
    /// # Errors
    ///
    /// As [`Self::add_effect`].
    pub fn add_effect_from(
        &mut self,
        player: PlayerHandle,
        effect: &str,
        amplifier: u8,
        duration: i32,
        particles: bool,
        source: Uuid,
    ) -> Result<(), Error> {
        let (player, amplifier) = (player.to_wit(), u32::from(amplifier));
        Ok(change::add_effect_from(
            player,
            effect,
            amplifier,
            duration,
            particles,
            &source.to_string(),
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
