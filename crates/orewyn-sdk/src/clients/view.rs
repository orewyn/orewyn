//! The view distance of one player (`host:clients`).

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::clients::{manage, read};

impl Ctx {
    /// The chunks around the player that it is sent. That is what a plugin gave it, or else
    /// the instance's view distance. It is never more than the client's own setting.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn view_distance(&self, player: PlayerHandle) -> Result<u32, Error> {
        Ok(read::view_distance(player.to_wit())?)
    }

    /// Gives the player a view distance of its own, 2 to 32 chunks, at the end of the tick.
    /// `plugin-limits.view-distance` and the client's setting limit it. It lasts until
    /// [`Self::clear_view_distance`], until the plugin stops or the player leaves.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn enter_arena(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ///     ctx.set_view_distance(player, 4)
    /// }
    /// # let _ = enter_arena;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, or `chunks` is not 2 to 32.
    pub fn set_view_distance(&mut self, player: PlayerHandle, chunks: u32) -> Result<(), Error> {
        Ok(manage::set_view_distance(player.to_wit(), chunks)?)
    }

    /// Takes back what this plugin set with [`Self::set_view_distance`].
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn clear_view_distance(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(manage::clear_view_distance(player.to_wit())?)
    }
}
