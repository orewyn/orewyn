//! What a hit and a totem look like, without either.

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::display::write;

impl Ctx {
    /// Tilts the player's screen as a hit does, and changes nothing else: no health, no
    /// damage event, no sound. `direction` is where the hit seems to come from, in degrees
    /// clockwise from where the player looks: 0 ahead, 90 the right, 180 behind.
    ///
    /// # Errors
    ///
    /// When the handle is stale or `direction` is not finite.
    pub fn show_hurt_tilt(&mut self, player: PlayerHandle, direction: f32) -> Result<(), Error> {
        Ok(write::hurt_tilt(player.to_wit(), direction)?)
    }

    /// Plays the totem animation and its sound with `item`, such as
    /// `minecraft:nether_star`, and saves nobody: the player holds the same as before, and
    /// others see nothing.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the instance does not know `item`.
    pub fn show_totem(&mut self, player: PlayerHandle, item: &str) -> Result<(), Error> {
        Ok(write::totem(player.to_wit(), item)?)
    }
}
