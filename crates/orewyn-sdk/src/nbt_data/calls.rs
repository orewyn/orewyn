//! The calls of `host:nbt`.

use alloc::vec::Vec;

use alloc::borrow::Cow;
use alloc::string::ToString;

use orewyn_shared::world::tag::{Compound, Tag, binary};

use super::DataTarget;
use crate::Ticket;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::nbt::{read, write};

impl DataTarget<'_> {
    /// The two arguments that name it.
    fn named(&self) -> (bool, Cow<'_, str>) {
        match *self {
            Self::Entity(uuid) => (false, uuid.to_string().into()),
            Self::Storage(id) => (true, id.into()),
        }
    }
}

/// The value as `{v: value}`.
fn packed(value: Tag) -> Vec<u8> {
    let mut held = Compound::new();
    held.insert("v".into(), value);
    binary::write(&held)
}

impl Ctx {
    /// Asks for what `path`, a vanilla NBT path such as `Inventory[0].id`, selects. An empty
    /// path is the whole compound. The answer arrives at `#[orewyn::data_read]`.
    ///
    /// # Errors
    ///
    /// The target or the path cannot be read, or the permission is missing.
    pub fn fetch_data(&mut self, target: DataTarget<'_>, path: &str) -> Result<Ticket, Error> {
        let (storage, name) = target.named();
        let ticket = read::get(storage, &name, path).map_err(Error::new)?;
        Ok(Ticket(ticket))
    }

    /// Deep-merges the compound that `snbt` writes, such as `{Health:5f}`, into every
    /// compound that `path` selects, as `/data merge` does. It needs `host:registry/read`
    /// too. [`Ctx::merge_data_tag`](Self::merge_data_tag) takes a value you built.
    ///
    /// # Errors
    ///
    /// The text is no SNBT, the target or the path cannot be read, the value is over 64 KiB
    /// or a permission is missing.
    pub fn merge_data(
        &mut self,
        target: DataTarget<'_>,
        path: &str,
        snbt: &str,
    ) -> Result<(), Error> {
        let value = self.parse_snbt(snbt)?;
        self.merge_data_tag(target, path, value)
    }

    /// As [`Ctx::merge_data`](Self::merge_data), with a value.
    ///
    /// # Errors
    ///
    /// See [`Ctx::merge_data`](Self::merge_data).
    pub fn merge_data_tag(
        &mut self,
        target: DataTarget<'_>,
        path: &str,
        value: Tag,
    ) -> Result<(), Error> {
        let (storage, name) = target.named();
        write::merge(storage, &name, path, &packed(value)).map_err(Error::new)
    }

    /// Puts `value` in every place that `path` selects, as `/data modify ... set` does.
    ///
    /// # Errors
    ///
    /// See [`Ctx::merge_data`](Self::merge_data).
    pub fn set_data(
        &mut self,
        target: DataTarget<'_>,
        path: &str,
        value: Tag,
    ) -> Result<(), Error> {
        let (storage, name) = target.named();
        write::set(storage, &name, path, &packed(value)).map_err(Error::new)
    }

    /// Takes away what `path` selects, as `/data remove` does.
    ///
    /// # Errors
    ///
    /// See [`Ctx::merge_data`](Self::merge_data).
    pub fn remove_data(&mut self, target: DataTarget<'_>, path: &str) -> Result<(), Error> {
        let (storage, name) = target.named();
        write::remove(storage, &name, path).map_err(Error::new)
    }
}
