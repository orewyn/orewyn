//! The calls of `host:data` about entities of plugins.

use super::{Data, entry};
use crate::ctx::Ctx;
use crate::data::DataValue;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::data::{read, write};

/// Names an entity of a plugin in a world: a number of this plugin, or `(plugin ID, number)` for
/// one of another plugin, as entity events and hits give them.
///
/// The values are saved with the entity and go when it is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityName<'a> {
    plugin: Option<&'a str>,
    number: u32,
}

impl From<u32> for EntityName<'_> {
    fn from(number: u32) -> Self {
        Self {
            plugin: None,
            number,
        }
    }
}

impl<'a> From<(&'a str, u32)> for EntityName<'a> {
    fn from((plugin, number): (&'a str, u32)) -> Self {
        Self {
            plugin: Some(plugin),
            number,
        }
    }
}

impl<'a> EntityName<'a> {
    /// The plugin ID as the host takes it, where empty is the calling plugin. Events give an
    /// empty ID for an entity that no plugin spawned, which must not name one of the caller's.
    fn wit(self) -> Result<(&'a str, u32), Error> {
        match self.plugin {
            Some("") => Err(Error::new("an entity of no plugin holds no values")),
            plugin => Ok((plugin.unwrap_or_default(), self.number)),
        }
    }
}

impl Ctx {
    /// The values of an entity of a plugin, as the last tick left them.
    ///
    /// # Errors
    ///
    /// No such entity in the world, which includes one spawned in this call.
    pub fn entity_data<'a>(
        &self,
        world: WorldHandle,
        entity: impl Into<EntityName<'a>>,
    ) -> Result<Data, Error> {
        let (plugin, number) = entity.into().wit()?;
        Data::parse(&read::entity(world.to_wit(), plugin, number)?)
    }

    fn write_entity_data(
        world: WorldHandle,
        entity: EntityName<'_>,
        key: &str,
        entry: &[u8],
    ) -> Result<(), Error> {
        let (plugin, number) = entity.wit()?;
        Ok(write::set_entity(
            world.to_wit(),
            plugin,
            number,
            key,
            entry,
        )?)
    }

    /// Stores a value on an entity of a plugin, for this plugin alone to change.
    ///
    /// # Errors
    ///
    /// No such entity, a key of another plugin that is not shared, or a limit.
    pub fn set_entity_data<'a>(
        &mut self,
        world: WorldHandle,
        entity: impl Into<EntityName<'a>>,
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        Self::write_entity_data(world, entity.into(), key, &entry(&value.into(), false))
    }

    /// As [`Ctx::set_entity_data`], and other plugins may change the value.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_entity_data`].
    pub fn share_entity_data<'a>(
        &mut self,
        world: WorldHandle,
        entity: impl Into<EntityName<'a>>,
        key: &str,
        value: impl Into<DataValue>,
    ) -> Result<(), Error> {
        Self::write_entity_data(world, entity.into(), key, &entry(&value.into(), true))
    }

    /// Removes a key of this plugin from an entity.
    ///
    /// # Errors
    ///
    /// As [`Ctx::set_entity_data`].
    pub fn remove_entity_data<'a>(
        &mut self,
        world: WorldHandle,
        entity: impl Into<EntityName<'a>>,
        key: &str,
    ) -> Result<(), Error> {
        Self::write_entity_data(world, entity.into(), key, &[])
    }
}
