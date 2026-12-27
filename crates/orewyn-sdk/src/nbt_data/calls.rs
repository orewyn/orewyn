//! The calls of `host:nbt`.

use alloc::vec::Vec;

use orewyn_shared::world::tag::{Compound, Tag, binary};

use super::DataTarget;
use crate::Ticket;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::nbt::{read, write};

impl DataTarget<'_> {
    /// The two arguments that name it.
    const fn named(&self) -> (bool, &str) {
        match *self {
            Self::Entity(uuid) => (false, uuid),
            Self::Storage(id) => (true, id),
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
    /// Asks for what `path`, a vanilla NBT path such as `Inventory[0].id`, selects; an empty
    /// path is the whole compound. The answer arrives at `#[orewyn::data_read]`.
    ///
    /// # Errors
    ///
    /// The target or the path cannot be read, or the permission is missing.
    pub fn data_get(&mut self, target: DataTarget<'_>, path: &str) -> Result<Ticket, Error> {
        let (storage, name) = target.named();
        let ticket = read::get(storage, name, path).map_err(Error::new)?;
        Ok(Ticket(ticket))
    }

    /// Deep-merges the compound that `snbt` writes, such as `{Health:5f}`, into every
    /// compound that `path` selects, as `/data merge` does. It needs `host:registry/read`
    /// too; [`Ctx::data_merge_tag`](Self::data_merge_tag) takes a value you built.
    ///
    /// # Errors
    ///
    /// The text is no SNBT, the target or the path cannot be read, the value is over 64 KiB
    /// or a permission is missing.
    pub fn data_merge(
        &mut self,
        target: DataTarget<'_>,
        path: &str,
        snbt: &str,
    ) -> Result<(), Error> {
        let value = self.parse_snbt(snbt)?;
        self.data_merge_tag(target, path, value)
    }

    /// As [`Ctx::data_merge`](Self::data_merge), with a value.
    ///
    /// # Errors
    ///
    /// See [`Ctx::data_merge`](Self::data_merge).
    pub fn data_merge_tag(
        &mut self,
        target: DataTarget<'_>,
        path: &str,
        value: Tag,
    ) -> Result<(), Error> {
        let (storage, name) = target.named();
        write::merge(storage, name, path, &packed(value)).map_err(Error::new)
    }

    /// Puts `value` in every place that `path` selects, as `/data modify ... set` does.
    ///
    /// # Errors
    ///
    /// See [`Ctx::data_merge`](Self::data_merge).
    pub fn data_set(
        &mut self,
        target: DataTarget<'_>,
        path: &str,
        value: Tag,
    ) -> Result<(), Error> {
        let (storage, name) = target.named();
        write::set(storage, name, path, &packed(value)).map_err(Error::new)
    }

    /// Takes away what `path` selects, as `/data remove` does.
    ///
    /// # Errors
    ///
    /// See [`Ctx::data_merge`](Self::data_merge).
    pub fn data_remove(&mut self, target: DataTarget<'_>, path: &str) -> Result<(), Error> {
        let (storage, name) = target.named();
        write::remove(storage, name, path).map_err(Error::new)
    }
}
