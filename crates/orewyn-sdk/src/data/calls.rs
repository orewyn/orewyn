//! The calls of `host:data`.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::tag::{Compound, Tag, binary};

use super::DataValue;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::data::{read, write};

/// The values of a world, a chunk, a block or a player, as the last tick left them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Data(Compound);

impl Data {
    fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        binary::read(bytes)
            .map(Self)
            .map_err(|e| Error::new(alloc::format!("{e}")))
    }

    fn entry(&self, key: &str) -> Option<&Compound> {
        match self.0.get(key) {
            Some(Tag::Compound(entry)) => Some(entry),
            _ => None,
        }
    }

    /// The value of a key, or `None` when there is none.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<DataValue> {
        DataValue::from_tag(self.entry(key)?.get("v")?)
    }

    /// Whether other plugins may change the value of a key.
    #[must_use]
    pub fn is_shared(&self, key: &str) -> bool {
        matches!(self.entry(key).and_then(|e| e.get("s")), Some(Tag::Byte(1)))
    }

    /// The keys that hold a value, of every plugin.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

fn entry(value: &DataValue, shared: bool) -> Vec<u8> {
    let mut out = Compound::from([("v".into(), value.to_tag())]);
    if shared {
        out.insert("s".into(), Tag::Byte(1));
    }
    binary::write(&out)
}

impl Ctx {
    /// The values of a world.
    ///
    /// # Errors
    ///
    /// When the handle is no live world.
    pub fn world_data(&self, world: WorldHandle) -> Result<Data, Error> {
        Data::parse(&read::world(world.to_wit())?)
    }

    /// Stores a value on a world, for this plugin alone to change. A saved world keeps it
    /// after a restart.
    ///
    /// # Errors
    ///
    /// A key of another plugin that is not shared, or a limit.
    pub fn set_world_data(
        &mut self,
        world: WorldHandle,
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        let entry = entry(&value.into(), false);
        Ok(write::set_world(world.to_wit(), key, &entry)?)
    }

    /// As [`Ctx::set_world_data`], and other plugins may change the value.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_world_data`].
    pub fn share_world_data(
        &mut self,
        world: WorldHandle,
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        let entry = entry(&value.into(), true);
        Ok(write::set_world(world.to_wit(), key, &entry)?)
    }

    /// Removes a key of this plugin from a world.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_world_data`].
    pub fn remove_world_data(&mut self, world: WorldHandle, key: &str) -> Result<(), Error> {
        Ok(write::set_world(world.to_wit(), key, &[])?)
    }

    /// The values of the chunk at chunk coordinates `[x, z]`.
    ///
    /// # Errors
    ///
    /// When the chunk is neither loaded nor fetched.
    pub fn chunk_data(&self, world: WorldHandle, [x, z]: [i32; 2]) -> Result<Data, Error> {
        Data::parse(&read::chunk(world.to_wit(), x, z)?)
    }

    /// The values of the block at a position.
    ///
    /// # Errors
    ///
    /// When its chunk is neither loaded nor fetched.
    pub fn block_data(&self, world: WorldHandle, [x, y, z]: [i32; 3]) -> Result<Data, Error> {
        Data::parse(&read::block(world.to_wit(), x, y, z)?)
    }

    /// Stores a value on a loaded chunk, for this plugin alone to change.
    ///
    /// # Errors
    ///
    /// A chunk that is not loaded, a key of another plugin that is not shared, or a limit.
    pub fn set_chunk_data(
        &mut self,
        world: WorldHandle,
        [x, z]: [i32; 2],
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        let entry = entry(&value.into(), false);
        Ok(write::set_chunk(world.to_wit(), x, z, key, &entry)?)
    }

    /// As [`Ctx::set_chunk_data`], and other plugins may change the value.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_chunk_data`].
    pub fn share_chunk_data(
        &mut self,
        world: WorldHandle,
        [x, z]: [i32; 2],
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        let entry = entry(&value.into(), true);
        Ok(write::set_chunk(world.to_wit(), x, z, key, &entry)?)
    }

    /// Removes a key of this plugin from a chunk.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_chunk_data`].
    pub fn remove_chunk_data(
        &mut self,
        world: WorldHandle,
        [x, z]: [i32; 2],
        key: &str,
    ) -> Result<(), Error> {
        Ok(write::set_chunk(world.to_wit(), x, z, key, &[])?)
    }

    /// Stores a value on a block of a loaded chunk, for this plugin alone to change. The
    /// block loses it when it becomes another block.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_chunk_data`].
    pub fn set_block_data(
        &mut self,
        world: WorldHandle,
        [x, y, z]: [i32; 3],
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        let entry = entry(&value.into(), false);
        Ok(write::set_block(world.to_wit(), x, y, z, key, &entry)?)
    }

    /// As [`Ctx::set_block_data`], and other plugins may change the value.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_chunk_data`].
    pub fn share_block_data(
        &mut self,
        world: WorldHandle,
        [x, y, z]: [i32; 3],
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        let entry = entry(&value.into(), true);
        Ok(write::set_block(world.to_wit(), x, y, z, key, &entry)?)
    }

    /// Removes a key of this plugin from a block.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_chunk_data`].
    pub fn remove_block_data(
        &mut self,
        world: WorldHandle,
        [x, y, z]: [i32; 3],
        key: &str,
    ) -> Result<(), Error> {
        Ok(write::set_block(world.to_wit(), x, y, z, key, &[])?)
    }

    /// The values of the player with this UUID, online or not.
    ///
    /// # Errors
    ///
    /// A text that is no UUID, or an instance that does not keep players.
    pub fn player_data(&self, uuid: &str) -> Result<Data, Error> {
        Data::parse(&read::player(uuid)?)
    }

    /// Stores a value on a player, online or not, for this plugin alone to change.
    ///
    /// # Errors
    ///
    /// A player who was never here, a key of another plugin that is not shared, or a limit.
    pub fn set_player_data(
        &mut self,
        uuid: &str,
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        Ok(write::set_player(uuid, key, &entry(&value.into(), false))?)
    }

    /// As [`Ctx::set_player_data`], and other plugins may change the value.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_player_data`].
    pub fn share_player_data(
        &mut self,
        uuid: &str,
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        Ok(write::set_player(uuid, key, &entry(&value.into(), true))?)
    }

    /// Removes a key of this plugin from a player.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_player_data`].
    pub fn remove_player_data(&mut self, uuid: &str, key: &str) -> Result<(), Error> {
        Ok(write::set_player(uuid, key, &[])?)
    }
}
