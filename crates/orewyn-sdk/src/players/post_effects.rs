//! Post effects: the shaders that change what a player sees, as `/posteffect` sets them.
//! Needs `host:players/state` to read and `host:players/change` to change.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn blur(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     if ctx.post_effects(player)?.is_empty() {
//!         ctx.add_post_effect(player, "minecraft:blur")?;
//!     }
//!     Ok(())
//! }
//! # let _ = blur;
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::players::{change, state};

impl Ctx {
    /// The post effects on a player's screen, in the order they were added.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn post_effects(&self, player: PlayerHandle) -> Result<Vec<String>, Error> {
        Ok(state::post_effects(player.to_wit())?)
    }

    /// Puts a post effect, such as `minecraft:blur`, on a player's screen, after those that
    /// are on it. One that is on it stays where it is. The effects are kept with the
    /// player's data, and a screen holds at most 1024. The client draws the effects that
    /// its resource packs have.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the effect is no `namespace:path` or the permission is
    /// missing.
    pub fn add_post_effect(&mut self, player: PlayerHandle, effect: &str) -> Result<(), Error> {
        Ok(change::add_post_effect(player.to_wit(), effect)?)
    }

    /// Takes a post effect off a player's screen.
    ///
    /// # Errors
    ///
    /// As [`Self::add_post_effect`].
    pub fn remove_post_effect(&mut self, player: PlayerHandle, effect: &str) -> Result<(), Error> {
        Ok(change::remove_post_effect(player.to_wit(), effect)?)
    }

    /// Takes every post effect off a player's screen.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn clear_post_effects(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(change::clear_post_effects(player.to_wit())?)
    }
}
