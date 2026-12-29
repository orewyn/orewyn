//! The values that a command argument holds as text, written as vanilla's commands take them
//! (`host:registry/read`). These are a component, an item with components, particle options
//! and an item predicate.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn gift(ctx: &mut Ctx, player: PlayerHandle, typed: &str) -> Result<(), Error> {
//!     let item = ctx.parse_item(typed)?;
//!     ctx.give_items(player, &[item])
//! }
//! # let _ = gift;
//! ```

mod item;
mod particle;
mod predicate;
mod split;
pub(crate) mod text;

use orewyn_shared::nbt;
use orewyn_shared::world::tag::Tag;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::text::Text;

pub use predicate::ItemPredicate;

impl Ctx {
    /// The value that `snbt` writes, such as `{a:1b}`, `[1,2]` or `"word"`: an argument of
    /// the kind `nbt`, `nbt_tag` or `component`. Needs `host:registry/read`.
    ///
    /// # Errors
    ///
    /// The text is no SNBT value or over 32 KiB, or the permission is missing.
    pub fn parse_snbt(&self, snbt: &str) -> Result<Tag, Error> {
        let bytes = crate::world::host::registry::read::snbt(snbt)?;
        nbt::read_unnamed(&bytes)
            .ok()
            .and_then(|mut held| held.remove("v"))
            .ok_or_else(|| Error::new("the instance sent a value that does not read"))
    }

    /// The text that a component writes: an argument of the kind `component`, such as
    /// `{text:"Hi",color:"gold"}`. `selector`, `score` and `nbt` parts are not read. Needs
    /// `host:registry/read`.
    ///
    /// # Errors
    ///
    /// The text is no component that can be read, or the permission is missing.
    pub fn parse_text(&self, component: &str) -> Result<Text, Error> {
        text::read(&self.parse_snbt(component)?)
    }
}
