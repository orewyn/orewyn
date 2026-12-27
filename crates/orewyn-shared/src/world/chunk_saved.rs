//! What a generator adds to a chunk that is saved and run with it, besides blocks and block
//! entities. These are entities and structure data, under vanilla's keys, in [`Chunk::opaque`].

use crate::world::chunk::Chunk;
use crate::world::prelude::*;
use crate::world::provider::ENTITIES_KEY;
use crate::world::tag::binary::{self, NotACompound};
use crate::world::tag::{Compound, Tag};

impl Chunk {
    /// Changes the data of the chunk that the chunk model does not hold, as the compound of
    /// vanilla's chunk NBT.
    fn edit_saved(&mut self, edit: impl FnOnce(&mut Compound)) -> Result<(), NotACompound> {
        let mut saved = if self.opaque.is_empty() {
            Compound::new()
        } else {
            binary::read(&self.opaque)?
        };
        edit(&mut saved);
        self.opaque = binary::write(&saved);
        Ok(())
    }

    /// Sets the value `key` of the chunk's NBT, such as `structures`.
    ///
    /// # Errors
    ///
    /// When the opaque part is not an NBT compound.
    pub fn set_saved(&mut self, key: &str, value: Tag) -> Result<(), NotACompound> {
        self.edit_saved(|saved| {
            saved.insert(key.into(), value);
        })
    }

    /// Adds an entity to the chunk, with vanilla's keys: at least `id` and `Pos`. The
    /// instance gives it a UUID where it has none.
    ///
    /// # Errors
    ///
    /// As [`Self::set_saved`].
    pub fn add_entity(&mut self, entity: Compound) -> Result<(), NotACompound> {
        self.edit_saved(|saved| {
            let mut list = match saved.remove(ENTITIES_KEY) {
                Some(Tag::List(list)) => list,
                _ => Vec::new(),
            };
            list.push(Tag::Compound(entity));
            saved.insert(ENTITIES_KEY.into(), Tag::List(list));
        })
    }
}
