//! The host message bus between the copies of one plugin.
//!
//! A message sent in tick N arrives at the start of tick N+1, in the order
//! of the sender's world, region and sequence number. Needs the permission
//! `host:bus/send` and a world-aware plugin world (`world-plugin` or `scoped-plugin`).
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn on_message(_ctx: &mut Ctx, m: &Message) {
//!     assert!(m.payload.len() < 1024 || m.from_world.is_empty());
//! }
//! # let _ = on_message;
//! ```

use alloc::string::String;
use alloc::vec::Vec;

/// A message from another copy of the same plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// The world of the sending copy.
    pub from_world: String,
    /// The region key of the sending copy; 0 below region scope.
    pub from_region: u64,
    /// The sender's sequence number.
    pub seq: u64,
    /// The bytes.
    pub payload: Vec<u8>,
}

#[cfg(orewyn_worlds)]
mod send {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::world::host::{
        bus::send as bus,
        players::message as players,
        worlds::{manage, read},
    };

    impl Ctx {
        /// Looks up a world by name.
        ///
        /// # Errors
        ///
        /// When the world does not exist or the permission is missing.
        pub fn world(&self, name: &str) -> Result<WorldHandle, Error> {
            Ok(WorldHandle::from_wit(read::lookup(name)?))
        }

        /// Sends bytes to the copy of this plugin in a world, by name.
        ///
        /// # Errors
        ///
        /// When the world is unknown or no copy lives there.
        pub fn send_to_world(&mut self, world: &str, payload: &[u8]) -> Result<(), Error> {
            let to = read::lookup(world)?;
            Ok(bus::send(to, payload)?)
        }

        /// Sends bytes to the copy of this plugin in another region of the
        /// same world, by region key. Needs region scope.
        ///
        /// # Errors
        ///
        /// When the key is unknown.
        pub fn send_to_region(&mut self, key: u64, payload: &[u8]) -> Result<(), Error> {
            Ok(bus::send_region(key, payload)?)
        }

        /// The time of day of a world in ticks, counted over all days: 0 is
        /// sunrise and one day is 24000.
        ///
        /// # Errors
        ///
        /// When the handle is not a live world handle.
        pub fn world_time(&self, world: WorldHandle) -> Result<u64, Error> {
            Ok(read::time(world.to_wit())?)
        }

        /// The number of players in a world. Needs `host:worlds/read`.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn player_count(&self, world: WorldHandle) -> Result<u32, Error> {
            Ok(read::player_count(world.to_wit())?)
        }

        /// Unloads a temporary world; its players go to the default world.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the world is not temporary.
        pub fn unload_world(&mut self, world: WorldHandle) -> Result<(), Error> {
            Ok(manage::unload(world.to_wit())?)
        }

        /// Moves a player to a world; the client shows it after this tick.
        ///
        /// # Errors
        ///
        /// When a handle is stale.
        pub fn move_player(
            &mut self,
            player: PlayerHandle,
            world: WorldHandle,
        ) -> Result<(), Error> {
            Ok(manage::move_player(player.to_wit(), world.to_wit())?)
        }

        /// Moves a player to a position of a world, which may be the one the player is in.
        ///
        /// # Errors
        ///
        /// When a handle is stale.
        pub fn move_player_to(
            &mut self,
            player: PlayerHandle,
            world: WorldHandle,
            [x, y, z]: [f64; 3],
        ) -> Result<(), Error> {
            let position = alloc::format!("{x} {y} {z}");
            Ok(manage::move_player_to(
                player.to_wit(),
                world.to_wit(),
                &position,
            )?)
        }

        /// Sends a plain system message to a player. Needs `host:players/message`.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn tell(&mut self, player: PlayerHandle, text: &str) -> Result<(), Error> {
            Ok(players::send(player.to_wit(), text)?)
        }
    }
}
