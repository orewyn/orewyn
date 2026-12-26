//! The time, weather and world border of one player: what only that player
//! sees, in place of the world's own.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn warn(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     ctx.player_time(player, 18_000, false)?;
//!     ctx.player_weather(player, Weather::Thunder)?;
//!     // A red screen edge within 10 blocks of a square 40 blocks wide.
//!     ctx.player_border(player, (0.5, 0.5), 40.0, 10)?;
//!     ctx.reset_player_border(player)
//! }
//! # let _ = warn;
//! ```

/// The weather that a player sees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weather {
    /// No rain.
    Clear,
    /// Rain, or snow in cold biomes.
    Rain,
    /// Rain under a dark sky.
    Thunder,
}

impl Weather {
    /// The name the host takes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Rain => "rain",
            Self::Thunder => "thunder",
        }
    }
}

#[cfg(orewyn_worlds)]
mod calls {

    use super::Weather;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::display::write;

    impl Ctx {
        /// Shows this player a time of day, in ticks as `/time set` takes them.
        /// With `moves` it goes on with the world's clock, else it stands still.
        /// It lasts until [`Ctx::reset_player_time`] or the player leaves.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn player_time(
            &mut self,
            player: PlayerHandle,
            time: u64,
            moves: bool,
        ) -> Result<(), Error> {
            Ok(write::player_time(player.to_wit(), time, moves)?)
        }

        /// Shows this player the world's own time again.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn reset_player_time(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::reset_player_time(player.to_wit())?)
        }

        /// Shows this player a weather of their own, until
        /// [`Ctx::reset_player_weather`] or the player leaves.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn player_weather(
            &mut self,
            player: PlayerHandle,
            weather: Weather,
        ) -> Result<(), Error> {
            Ok(write::player_weather(player.to_wit(), weather.name())?)
        }

        /// Shows this player the world's own weather again.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn reset_player_weather(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::reset_player_weather(player.to_wit())?)
        }

        /// Shows this player a world border of their own: `size` blocks wide around
        /// `center` (x and z), with a red screen edge within `warning` blocks of it.
        /// The server holds nobody to it; the client itself does not walk through
        /// it. It lasts until [`Ctx::reset_player_border`] or the player leaves.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the permission is missing, the centre is
        /// beyond 29999984 or the width is not 1 to 59999968.
        pub fn player_border(
            &mut self,
            player: PlayerHandle,
            center: (f64, f64),
            size: f64,
            warning: u32,
        ) -> Result<(), Error> {
            let (x, z) = center;
            Ok(write::player_border(
                player.to_wit(),
                x,
                z,
                size,
                warning,
            )?)
        }

        /// Shows this player the world's own border again.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn reset_player_border(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::reset_player_border(player.to_wit())?)
        }
    }
}
