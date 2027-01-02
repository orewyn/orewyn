//! The calls of `host:nbt`.

use alloc::vec::Vec;

use alloc::borrow::Cow;
use alloc::string::ToString;

use orewyn_shared::nbt;
use orewyn_shared::world::tag::{Compound, Tag};

use super::{DataTarget, Edited, TagEdit, matches};
use crate::Ticket;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::text::Text;
use crate::values::text;
use crate::world::host::nbt::{path as on_value, player_read, player_write, read, write};

/// How a target is named to the instance.
enum Named<'a> {
    /// An entity, or with `true` a command storage.
    Data(bool, Cow<'a, str>),
    /// The saved data of a player.
    Player(alloc::string::String),
}

impl DataTarget<'_> {
    fn named(&self) -> Named<'_> {
        match *self {
            Self::Entity(uuid) => Named::Data(false, uuid.to_string().into()),
            Self::Storage(id) => Named::Data(true, id.into()),
            Self::Player(uuid) => Named::Player(uuid.to_string()),
        }
    }
}

/// The value as `{v: value}`.
fn packed(value: Tag) -> Vec<u8> {
    let mut held = Compound::new();
    held.insert("v".into(), value);
    nbt::write_unnamed(&held)
}

/// The answer of a change: what it did, and the value as it is now if it changed.
fn edited(bytes: &[u8]) -> Option<(Edited, Option<Compound>)> {
    let (&code, rest) = bytes.split_first()?;
    let fault = match code {
        0 => {
            let (count, new) = rest.split_first_chunk::<4>()?;
            let count = u32::from_le_bytes(*count) as usize;
            let new = match count {
                0 => None,
                _ => Some(nbt::read_unnamed(new).ok()?),
            };
            return Some((Edited::Changed(count), new));
        }
        1 => Edited::NothingFound,
        2 => Edited::NotCompound,
        3 => Edited::NotList,
        5 => Edited::BadIndex,
        _ => Edited::WrongType,
    };
    Some((fault, None))
}

impl Ctx {
    /// What `path` selects in `value`, such as the NBT of a block entity: every match, and
    /// none when nothing matches. Needs `host:registry/read`.
    ///
    /// # Errors
    ///
    /// The path cannot be read, the value is over 2 MiB or the permission is missing.
    pub fn select_tag(&mut self, value: &Compound, path: &str) -> Result<Vec<Tag>, Error> {
        let bytes = on_value::select(&nbt::write_unnamed(value), path).map_err(Error::new)?;
        matches(&bytes)
    }

    /// Changes `value` at `path` at once, as `/data` changes a block entity. Unless it
    /// answers [`Edited::Changed`] with a number over 0, `value` stays as it was. Needs
    /// `host:registry/read`.
    ///
    /// ```
    /// use orewyn::nbt_data::{Compound, Edited, Tag, TagEdit};
    /// use orewyn::prelude::*;
    ///
    /// fn lock(ctx: &mut Ctx, chest: &mut Compound) -> Result<Edited, Error> {
    ///     let key = Tag::String("vault".into());
    ///     ctx.write_tag(chest, "lock", TagEdit::Set(&key))
    /// }
    /// # let _ = lock;
    /// ```
    ///
    /// # Errors
    ///
    /// The path or the value of the change cannot be read, a size limit is passed or the
    /// permission is missing.
    pub fn write_tag(
        &mut self,
        value: &mut Compound,
        path: &str,
        edit: TagEdit<'_>,
    ) -> Result<Edited, Error> {
        let data = nbt::write_unnamed(value);
        let bytes = match edit {
            TagEdit::Merge(with) => on_value::merge(&data, path, &packed(with.clone())),
            TagEdit::Set(to) => on_value::set(&data, path, &packed(to.clone())),
            TagEdit::Remove => on_value::remove(&data, path),
            TagEdit::Insert(index, element) => {
                on_value::insert(&data, path, index, &packed(element.clone()))
            }
        }
        .map_err(Error::new)?;
        let (done, new) = edited(&bytes)
            .ok_or_else(|| Error::new("the instance sent data that does not read"))?;
        if let Some(new) = new {
            *value = new;
        }
        Ok(done)
    }

    /// The text that vanilla shows for `value`: its SNBT in one line, coloured, as
    /// `/data get` answers. Needs `host:registry/read`.
    ///
    /// # Errors
    ///
    /// The value is over 256 KiB or the permission is missing.
    pub fn show_tag(&mut self, value: &Tag) -> Result<Text, Error> {
        let bytes = on_value::show(&packed(value.clone())).map_err(Error::new)?;
        let shown = nbt::read_unnamed(&bytes)
            .map_err(|_| Error::new("the instance sent data that does not read"))?;
        text::read(&Tag::Compound(shown))
    }

    /// Asks for what `path`, a vanilla NBT path such as `Inventory[0].id`, selects. An empty
    /// path is the whole compound. The answer arrives at `#[orewyn::data_read]`.
    ///
    /// # Errors
    ///
    /// The target or the path cannot be read, or the permission is missing.
    pub fn fetch_data(&mut self, target: DataTarget<'_>, path: &str) -> Result<Ticket, Error> {
        let ticket = match target.named() {
            Named::Data(storage, name) => read::get(storage, &name, path),
            Named::Player(uuid) => player_read::get(&uuid, path),
        }
        .map_err(Error::new)?;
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
        let value = packed(value);
        match target.named() {
            Named::Data(storage, name) => write::merge(storage, &name, path, &value),
            Named::Player(uuid) => player_write::merge(&uuid, path, &value),
        }
        .map_err(Error::new)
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
        let value = packed(value);
        match target.named() {
            Named::Data(storage, name) => write::set(storage, &name, path, &value),
            Named::Player(uuid) => player_write::set(&uuid, path, &value),
        }
        .map_err(Error::new)
    }

    /// Takes away what `path` selects, as `/data remove` does.
    ///
    /// # Errors
    ///
    /// See [`Ctx::merge_data`](Self::merge_data).
    pub fn remove_data(&mut self, target: DataTarget<'_>, path: &str) -> Result<(), Error> {
        match target.named() {
            Named::Data(storage, name) => write::remove(storage, &name, path),
            Named::Player(uuid) => player_write::remove(&uuid, path),
        }
        .map_err(Error::new)
    }
}
