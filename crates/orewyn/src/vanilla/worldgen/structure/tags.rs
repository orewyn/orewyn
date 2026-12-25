//! The biome tags that a structure type reads by name, read once.

use std::collections::BTreeSet;
use std::rc::Rc;

use super::data::biome_tag;
use super::library::Library;
use crate::vanilla::worldgen::data::DataError;

impl Library {
    /// The members of the biome tag `tag`, with nested tags expanded.
    ///
    /// # Errors
    /// When the tag file is missing or malformed.
    pub(crate) fn biome_tag(&self, tag: &str) -> Result<Rc<BTreeSet<String>>, DataError> {
        if let Some(found) = self.tags.borrow().get(tag) {
            return Ok(Rc::clone(found));
        }
        let members = Rc::new(biome_tag(&self.root, tag)?);
        self.tags
            .borrow_mut()
            .insert(tag.to_owned(), Rc::clone(&members));
        Ok(members)
    }
}
