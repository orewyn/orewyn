//! An item predicate, as `clear` takes it: `#planks`, `diamond_sword[damage=3]` or
//! `*[custom_data~{kit:1b}]`. The instance matches it, as it knows the default components of
//! each item.

use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::items::{Item, pack};
use crate::world::host::registry::read;

/// An item predicate, made by [`Ctx::parse_item_predicate`](crate::Ctx).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemPredicate(String);

impl ItemPredicate {
    /// Whether the item passes, with its default components. Needs `host:registry/read`.
    ///
    /// # Errors
    ///
    /// The instance has no such item, or the permission is missing.
    pub fn matches(&self, _ctx: &mut Ctx, item: &Item) -> Result<bool, Error> {
        let mut bytes = Vec::new();
        pack(&mut bytes, 0, Some(item))?;
        Ok(read::item_matches(&self.0, &bytes)?)
    }
}

impl Ctx {
    /// The predicate that `text` writes: an argument of the kind `item_predicate`, with every
    /// test and sub-predicate that vanilla reads. Needs `host:registry/read`.
    ///
    /// # Errors
    ///
    /// No such item, tag or component, the text does not read, or the permission is missing.
    pub fn parse_item_predicate(&mut self, text: &str) -> Result<ItemPredicate, Error> {
        read::item_matches(text, &[])?;
        Ok(ItemPredicate(text.into()))
    }
}
