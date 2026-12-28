//! The calls of `host:data` about entities.

use alloc::format;
use alloc::string::String;

use super::{Data, entry};
use crate::ctx::Ctx;
use crate::data::DataValue;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::data::{read, write};

/// Names an entity in a world. It is a number of this plugin, `(plugin ID, number)` for
/// one of another plugin, or [`EntityName::Uuid`]. That takes the UUID of any entity but
/// a player, as events, rays and sensors give them. Only the UUID names one that no plugin
/// spawned, such as a zombie of the spawn cycle, a dropped item or a placed armour stand.
///
/// The values are saved with the entity and go when it is removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EntityName<'a> {
    /// An entity of a plugin, `None` for the calling one.
    Spawned(Option<&'a str>, u32),
    /// The UUID of any entity.
    Uuid(u128),
}

impl From<u32> for EntityName<'_> {
    fn from(number: u32) -> Self {
        Self::Spawned(None, number)
    }
}

impl<'a> From<(&'a str, u32)> for EntityName<'a> {
    fn from((plugin, number): (&'a str, u32)) -> Self {
        Self::Spawned(Some(plugin), number)
    }
}

/// The plugin ID as the host takes it, where empty is the calling plugin. Events give an
/// empty ID for an entity that no plugin spawned, which must not name one of the caller's.
fn plugin_id(plugin: Option<&str>) -> Result<&str, Error> {
    match plugin {
        Some("") => Err(Error::new(
            "an entity of no plugin has no number: name it by its UUID",
        )),
        plugin => Ok(plugin.unwrap_or_default()),
    }
}

/// The 32 hex digits that the host reads a UUID from.
fn hex(uuid: u128) -> String {
    format!("{uuid:032x}")
}

impl Ctx {
    /// The values of an entity, as the kernel last took them in.
    ///
    /// # Errors
    ///
    /// No such entity in the world, which includes one spawned in this call.
    pub fn entity_data<'a>(
        &self,
        world: WorldHandle,
        entity: impl Into<EntityName<'a>>,
    ) -> Result<Data, Error> {
        let world = world.to_wit();
        let bytes = match entity.into() {
            EntityName::Spawned(plugin, number) => read::entity(world, plugin_id(plugin)?, number)?,
            EntityName::Uuid(uuid) => read::any_entity(world, &hex(uuid))?,
        };
        Data::parse(&bytes)
    }

    fn write_entity_data(
        world: WorldHandle,
        entity: EntityName<'_>,
        key: &str,
        entry: &[u8],
    ) -> Result<(), Error> {
        let world = world.to_wit();
        match entity {
            EntityName::Spawned(plugin, number) => {
                write::set_entity(world, plugin_id(plugin)?, number, key, entry)?;
            }
            EntityName::Uuid(uuid) => write::set_any_entity(world, &hex(uuid), key, entry)?,
        }
        Ok(())
    }

    /// Stores a value on an entity, for this plugin alone to change.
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

    /// As [`Ctx::set_entity_data`], and other plugins can change the value.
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
