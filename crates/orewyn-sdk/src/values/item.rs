//! An item with components, as `give` takes it: `diamond_sword[damage=3]`.

use crate::ctx::Ctx;
use crate::error::Error;
use crate::items::{Item, entries};
use crate::world::host::registry::read;

impl Ctx {
    /// One of the item that `text` writes, with its components: an argument of the kind
    /// `item`, such as `diamond_sword[damage=3,custom_name={text:"Spark"}]` or
    /// `stick[!max_stack_size]`. The instance reads it as it reads `give`. Needs
    /// `host:registry/read`.
    ///
    /// # Errors
    ///
    /// No such item or component, the text does not read, or the permission is missing.
    pub fn parse_item(&mut self, text: &str) -> Result<Item, Error> {
        let bytes = read::written_item(text)?;
        let item = entries(&bytes)?.into_iter().find_map(|(_, item)| item);
        item.ok_or_else(|| Error::new("the instance sent no item"))
    }
}
