//! The leashes of any mob or boat (`host:entities/any`). A player's click ties and takes off
//! leashes without a plugin. These calls are for what else a plugin makes of a leash.

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::entities::any;
use alloc::string::{String, ToString};

impl Ctx {
    /// Ties the leash of the mob or boat `uuid` to `holder`, a player, mob or boat within 12
    /// blocks, in place of whoever held it. No lead is spent or dropped. It needs
    /// `host:entities/any`, and applies at the end of the tick.
    ///
    /// With `by`, it happens in the name of that player: the plugins can refuse it as
    /// `orewyn:player/leash-entity`, and `holder` cannot be another player.
    ///
    /// ```
    /// use orewyn::Uuid;
    /// use orewyn::prelude::*;
    ///
    /// fn pass_on(ctx: &mut Ctx, led: Uuid, to: Uuid, player: Uuid) -> Result<(), Error> {
    ///     ctx.set_leash_any(led, to, Some(player))
    /// }
    /// # let _ = pass_on;
    /// ```
    ///
    /// # Errors
    ///
    /// When a UUID is no UUID.
    pub fn set_leash_any(
        &mut self,
        uuid: Uuid,
        holder: Uuid,
        by: Option<Uuid>,
    ) -> Result<(), Error> {
        let (uuid, holder) = (uuid.to_string(), holder.to_string());
        Ok(any::leash(&uuid, &holder, &name(by))?)
    }

    /// Takes the leash off the mob or boat `uuid`, without a drop. `by` is as for
    /// [`Self::set_leash_any`], with `orewyn:player/unleash-entity`.
    ///
    /// # Errors
    ///
    /// When a UUID is no UUID.
    pub fn remove_leash_any(&mut self, uuid: Uuid, by: Option<Uuid>) -> Result<(), Error> {
        Ok(any::unleash(&uuid.to_string(), &name(by))?)
    }
}

fn name(player: Option<Uuid>) -> String {
    player.map_or_else(String::new, |p| p.to_string())
}
