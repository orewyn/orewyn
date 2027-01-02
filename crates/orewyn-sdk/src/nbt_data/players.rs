//! The calls of `host:nbt/player-read` and `player-write`. They are calls of their own and
//! no [`DataTarget`](super::DataTarget). A plugin that does not make them then does not
//! import them, and needs no permission for them.

use alloc::string::ToString;

use orewyn_shared::world::tag::Tag;

use super::calls::packed;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::nbt::{player_read, player_write};
use crate::{Ticket, Uuid};

impl Ctx {
    /// As [`Ctx::fetch_data`](Self::fetch_data), on the saved data of a player, online or
    /// not. One who never was here answers why. Needs `host:nbt/player-read`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn ender_chest(ctx: &mut Ctx, player: orewyn::Uuid) -> Result<(), Error> {
    ///     ctx.fetch_player_nbt(player, "EnderItems")?;
    ///     Ok(())
    /// }
    /// # let _ = ender_chest;
    /// ```
    ///
    /// # Errors
    ///
    /// The path cannot be read, too many calls are open or the permission is missing.
    pub fn fetch_player_nbt(&mut self, player: Uuid, path: &str) -> Result<Ticket, Error> {
        let ticket = player_read::get(&player.to_string(), path).map_err(Error::new)?;
        Ok(Ticket(ticket))
    }

    /// As [`Ctx::merge_data_tag`](Self::merge_data_tag), on the saved data of a player.
    /// Needs `host:nbt/player-write`.
    ///
    /// # Errors
    ///
    /// The path cannot be read, the value is over 64 KiB, too many calls are open or the
    /// permission is missing.
    pub fn merge_player_nbt(&mut self, player: Uuid, path: &str, value: Tag) -> Result<(), Error> {
        let value = packed(value);
        player_write::merge(&player.to_string(), path, &value).map_err(Error::new)
    }

    /// As [`Ctx::set_data`](Self::set_data), on the saved data of a player. Needs
    /// `host:nbt/player-write`.
    ///
    /// # Errors
    ///
    /// See [`Ctx::merge_player_nbt`](Self::merge_player_nbt).
    pub fn set_player_nbt(&mut self, player: Uuid, path: &str, value: Tag) -> Result<(), Error> {
        let value = packed(value);
        player_write::set(&player.to_string(), path, &value).map_err(Error::new)
    }

    /// As [`Ctx::remove_data`](Self::remove_data), on the saved data of a player. Needs
    /// `host:nbt/player-write`.
    ///
    /// # Errors
    ///
    /// See [`Ctx::merge_player_nbt`](Self::merge_player_nbt).
    pub fn remove_player_nbt(&mut self, player: Uuid, path: &str) -> Result<(), Error> {
        player_write::remove(&player.to_string(), path).map_err(Error::new)
    }
}
