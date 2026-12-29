//! The calls of `host:data` about players.

use super::{Data, entry};
use crate::Uuid;
use crate::ctx::Ctx;
use crate::data::DataValue;
use crate::error::Error;
use crate::world::host::data::{read, write};
use alloc::string::ToString;

impl Ctx {
    /// The values of the player with this UUID, online or not.
    ///
    /// # Errors
    ///
    /// A text that is no UUID, or an instance that does not keep players.
    pub fn player_data(&self, uuid: Uuid) -> Result<Data, Error> {
        Data::parse(&read::player(&uuid.to_string())?)
    }

    /// Stores a value on a player, online or not, for this plugin alone to change.
    ///
    /// # Errors
    ///
    /// A player who was never here, a key of another plugin that is not shared, or a limit.
    pub fn set_player_data(
        &mut self,
        uuid: Uuid,
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        Ok(write::set_player(
            &uuid.to_string(),
            key,
            &entry(&value.into(), false),
        )?)
    }

    /// As [`Ctx::set_player_data`], and other plugins can change the value.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_player_data`].
    pub fn share_player_data(
        &mut self,
        uuid: Uuid,
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        Ok(write::set_player(
            &uuid.to_string(),
            key,
            &entry(&value.into(), true),
        )?)
    }

    /// Removes a key of this plugin from a player.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_player_data`].
    pub fn remove_player_data(&mut self, uuid: Uuid, key: &str) -> Result<(), Error> {
        Ok(write::set_player(&uuid.to_string(), key, &[])?)
    }
}
