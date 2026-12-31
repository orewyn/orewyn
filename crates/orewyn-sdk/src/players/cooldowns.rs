//! Item cooldowns: how long a player cannot use an item. Needs `host:players/state` to
//! read and `host:players/change` to change.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn dash(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     if ctx.cooldown(player, "minecraft:feather")? == 0 {
//!         ctx.set_velocity(player, [0.0, 1.0, 0.0])?;
//!         ctx.set_cooldown(player, "minecraft:feather", 100)?;
//!     }
//!     Ok(())
//! }
//! # let _ = dash;
//! ```

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::players::{change, state};

impl Ctx {
    /// The ticks that a cooldown group of a player has left, or 0.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the group is no `namespace:path` or the permission is
    /// missing.
    pub fn cooldown(&self, player: PlayerHandle, group: &str) -> Result<u32, Error> {
        Ok(state::cooldown(player.to_wit(), group)?)
    }

    /// Keeps a player from using the items of a cooldown group for `ticks` ticks; 0 ends
    /// the cooldown. The group of an item is its ID, such as `minecraft:ender_pearl`,
    /// unless its `use_cooldown` component names another. The client draws the cooldown
    /// over the items, and a respawn and a quit end it.
    ///
    /// # Errors
    ///
    /// As [`Self::cooldown`].
    pub fn set_cooldown(
        &mut self,
        player: PlayerHandle,
        group: &str,
        ticks: u32,
    ) -> Result<(), Error> {
        Ok(change::set_cooldown(player.to_wit(), group, ticks)?)
    }
}
