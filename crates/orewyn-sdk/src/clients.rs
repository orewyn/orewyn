//! A player's client: kick, setback teleport, game mode and abilities,
//! what the client said about itself and its latency (`host:clients`).
//! Reads need `host:clients/read` and may run in decide; changes need
//! `host:clients/manage` and apply after this tick's calls.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn back(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     ctx.teleport(player, [0.5, 64.0, 0.5], [0.0, 0.0])?;
//!     if ctx.game_mode(player)? == GameMode::Spectator {
//!         ctx.set_game_mode(player, GameMode::Adventure)?;
//!     }
//!     Ok(())
//! }
//! # let _ = back;
//! ```

use alloc::format;
use alloc::string::String;

mod info;
mod riding;
mod stance;
#[cfg(orewyn_worlds)]
mod travel;
pub use info::ClientInfo;
pub use riding::Ride;
pub use stance::Stance;

/// A game mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    /// `survival`.
    Survival,
    /// `creative`.
    Creative,
    /// `adventure`.
    Adventure,
    /// `spectator`: every player joins as one.
    Spectator,
}

impl GameMode {
    /// The vanilla name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
            Self::Adventure => "adventure",
            Self::Spectator => "spectator",
        }
    }

    /// The game mode with this vanilla name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::Survival,
            Self::Creative,
            Self::Adventure,
            Self::Spectator,
        ]
        .into_iter()
        .find(|m| m.name() == name)
    }
}

/// A player's ability flags and speeds.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the four ability flags of the protocol"
)]
pub struct Abilities {
    /// Takes no damage.
    pub invulnerable: bool,
    /// Flies now.
    pub flying: bool,
    /// May start flying.
    pub may_fly: bool,
    /// Breaks blocks at once.
    pub instabuild: bool,
    /// The flying speed; vanilla 0.05.
    pub fly_speed: f32,
    /// The walking speed; vanilla 0.1.
    pub walk_speed: f32,
}

#[cfg_attr(
    not(orewyn_worlds),
    allow(dead_code, reason = "used by the world calls")
)]
impl Abilities {
    // ponytail: abilities cross the contract as `key=value` lines because
    // contract values have no records or floats yet. Upgrade path: a WIT record.
    pub(crate) fn to_text(self) -> String {
        format!(
            "invulnerable={}\nflying={}\nmay-fly={}\ninstabuild={}\nfly-speed={}\nwalk-speed={}",
            self.invulnerable,
            self.flying,
            self.may_fly,
            self.instabuild,
            self.fly_speed,
            self.walk_speed
        )
    }

    pub(crate) fn from_text(text: &str) -> Self {
        let mut a = Self {
            invulnerable: false,
            flying: false,
            may_fly: false,
            instabuild: false,
            fly_speed: 0.05,
            walk_speed: 0.1,
        };
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let flag = v == "true";
            match k {
                "invulnerable" => a.invulnerable = flag,
                "flying" => a.flying = flag,
                "may-fly" => a.may_fly = flag,
                "instabuild" => a.instabuild = flag,
                "fly-speed" => a.fly_speed = v.parse().unwrap_or(a.fly_speed),
                "walk-speed" => a.walk_speed = v.parse().unwrap_or(a.walk_speed),
                _ => {}
            }
        }
        a
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::format;

    use super::{Abilities, GameMode};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::clients::{manage, read};

    impl Ctx {
        /// Ends a player's connection; the client shows `reason`.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn kick(&mut self, player: PlayerHandle, reason: &str) -> Result<(), Error> {
            Ok(manage::kick(player.to_wit(), reason)?)
        }

        /// Moves a player within its world: a setback. `rotation` is
        /// `[yaw, pitch]`. The host drops the client's moves until the client
        /// confirms, and the player's position is the target from this tick.
        ///
        /// # Errors
        ///
        /// When the handle is stale or a value is not finite.
        pub fn teleport(
            &mut self,
            player: PlayerHandle,
            [x, y, z]: [f64; 3],
            [yaw, pitch]: [f32; 2],
        ) -> Result<(), Error> {
            let at = format!("{x} {y} {z} {yaw} {pitch}");
            Ok(manage::teleport(player.to_wit(), &at)?)
        }

        /// Sends a ping. The client answers when it has read everything sent
        /// before it: subscribe to [`PlayerPong`](crate::events::PlayerPong).
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn ping(&mut self, player: PlayerHandle, id: i32) -> Result<(), Error> {
            Ok(manage::ping(player.to_wit(), id)?)
        }

        /// Sends a custom payload, a plugin message, to a player's client.
        /// `channel` is `namespace:path`; `data` is at most 32767 bytes.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the channel is no identifier or the
        /// data is too long; the error says which.
        pub fn send_payload(
            &mut self,
            player: PlayerHandle,
            channel: &str,
            data: &[u8],
        ) -> Result<(), Error> {
            Ok(manage::send_payload(player.to_wit(), channel, data)?)
        }

        /// A player's game mode.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn game_mode(&self, player: PlayerHandle) -> Result<GameMode, Error> {
            let name = read::game_mode(player.to_wit())?;
            GameMode::parse(&name).ok_or_else(|| Error::from(format!("game mode `{name}`")))
        }

        /// Sets a player's game mode and the abilities vanilla gives it.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn set_game_mode(&mut self, player: PlayerHandle, mode: GameMode) -> Result<(), Error> {
            Ok(manage::set_game_mode(player.to_wit(), mode.name())?)
        }

        /// A player's abilities.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn abilities(&self, player: PlayerHandle) -> Result<Abilities, Error> {
            Ok(Abilities::from_text(&read::abilities(player.to_wit())?))
        }

        /// Sets a player's abilities.
        ///
        /// # Errors
        ///
        /// When the handle is stale or a speed is not finite.
        pub fn set_abilities(&mut self, player: PlayerHandle, a: Abilities) -> Result<(), Error> {
            Ok(manage::set_abilities(player.to_wit(), &a.to_text())?)
        }
    }
}
