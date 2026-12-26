//! An item with components, as `give` takes it: `diamond_sword[damage=3]`.

use orewyn_shared::world::tag::Tag;

use super::split::{bracketed, namespaced, split};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::items::Item;

impl Ctx {
    /// One of the item that `text` writes, with its components: an argument of the kind
    /// `item`, such as `diamond_sword[damage=3,custom_name={text:"Spark"}]`. Removing a
    /// default component (`!`) is not read. Needs `host:registry/read`.
    ///
    /// # Errors
    ///
    /// No such item, the text does not read, or the permission is missing.
    pub fn parse_item(&mut self, text: &str) -> Result<Item, Error> {
        let bad = || Error::new(alloc::format!("not an item: {text}"));
        let (id, components) = bracketed(text, '[', ']').ok_or_else(bad)?;
        self.item_properties(id)?;
        let mut item = Item::new(&namespaced(id));
        for entry in split(components.unwrap_or_default(), ',') {
            if entry.trim().is_empty() {
                continue;
            }
            let (name, value) = entry.split_once('=').ok_or_else(bad)?;
            let name = namespaced(name.trim());
            if name.contains('!') {
                return Err(bad());
            }
            let value = self.parse_snbt(value.trim())?;
            item = match (name.as_str(), value) {
                ("minecraft:damage", Tag::Int(used)) => {
                    item.damage(u32::try_from(used).map_err(|_| bad())?)
                }
                ("minecraft:damage", _) => return Err(bad()),
                (_, value) => item.component(&name, value),
            };
        }
        Ok(item)
    }
}
