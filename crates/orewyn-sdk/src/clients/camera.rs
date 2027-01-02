//! What a spectator views through (`host:clients/manage`).

use alloc::string::ToString;

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::clients::manage;

impl Ctx {
    /// Gives a spectator the view through the player, entity or NPC with the UUID `target`, as
    /// `/spectate` does, at the end of the tick. The player goes to it, also in another world, and
    /// follows it. Its own UUID gives it its own view back.
    ///
    /// The view ends when the player sneaks, is teleported or leaves spectator mode. It ends when
    /// the target leaves the world, too.
    ///
    /// Nothing happens for a player who is no spectator. Nor when nobody has the UUID, or what has
    /// it is hidden from the player.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn watch(ctx: &mut Ctx, player: PlayerHandle, what: &Entity) -> Result<(), Error> {
    ///     ctx.set_game_mode(player, GameMode::Spectator)?;
    ///     ctx.spectate(player, what.uuid)
    /// }
    /// # let _ = watch;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn spectate(&mut self, player: PlayerHandle, target: Uuid) -> Result<(), Error> {
        Ok(manage::set_camera(player.to_wit(), &target.to_string())?)
    }

    /// What a player views through as a spectator, as of the start of this tick. It is `None`
    /// with its own view. It needs `host:clients/read`. You can call it in decide.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    #[cfg(orewyn_worlds)]
    pub fn spectating(&self, player: PlayerHandle) -> Result<Option<Uuid>, Error> {
        let text = crate::world::host::clients::read::spectating(player.to_wit())?;
        Ok(text.parse().ok())
    }

    /// Gives a spectator its own view back, where the camera was. Nothing happens for a player
    /// who views through nothing.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn stop_spectating(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(manage::reset_camera(player.to_wit())?)
    }
}
