//! The fixed facts of blocks, items and biomes that `host:registry` answers with. The answers never
//! change while an instance runs.

use crate::world::BlockPos;
use crate::world::prelude::*;

/// Facts and tags of the blocks, items and biomes of the running version. Texts are the `key=value`
/// lines that the contract documents.
pub trait Facts: Send + Sync + core::fmt::Debug {
    /// Reads the data now, so that no tick waits for it.
    ///
    /// # Errors
    ///
    /// When the data is missing or has another shape.
    fn load(&self) -> Result<(), String>;

    /// The properties of a block state.
    ///
    /// # Errors
    ///
    /// When no such state exists or the data is missing.
    fn block(&self, state: u32) -> Result<String, String>;

    /// Whether rain, not snow, falls at `pos` in the biome named `biome` when it rains.
    fn rainy(&self, biome: &str, pos: BlockPos) -> bool;

    /// The properties of an item.
    ///
    /// # Errors
    ///
    /// When no such item exists.
    fn item(&self, name: &str) -> Result<String, String>;

    /// The members of a tag of `registry` (`block` or `item`), one on each line.
    ///
    /// # Errors
    ///
    /// When there is no such registry or tag.
    fn tag(&self, registry: &str, tag: &str) -> Result<String, String>;

    /// Whether a block or item is in a tag. A state can name a block.
    ///
    /// # Errors
    ///
    /// When there is no such registry, tag, block or item.
    fn tagged(&self, registry: &str, tag: &str, member: &str) -> Result<bool, String>;

    /// Whether mining the state with the item drops the block. `""` is an empty hand.
    ///
    /// # Errors
    ///
    /// When no such item or state exists.
    fn correct_tool(&self, item: &str, state: u32) -> Result<bool, String>;

    /// The state with one property changed.
    ///
    /// # Errors
    ///
    /// When the block has no such property, or the property no such value.
    fn with_property(&self, state: u32, property: &str, value: &str) -> Result<u32, String>;

    /// The ID of a biome. You can leave out the `minecraft:` namespace.
    ///
    /// # Errors
    ///
    /// When the registry has no such biome.
    fn biome_id(&self, name: &str) -> Result<u32, String>;

    /// The name of a biome ID.
    ///
    /// # Errors
    ///
    /// When the registry has no such ID.
    fn biome_name(&self, id: u32) -> Result<String, String>;

    /// The climate of a biome ID.
    ///
    /// # Errors
    ///
    /// When the registry has no such ID, or the data has no climate for it.
    fn biome_climate(&self, id: u32) -> Result<String, String>;

    /// One of the item that `text` writes as a command does, packed as
    /// [`item_stacks`](crate::world::item_stacks) packs it.
    ///
    /// # Errors
    ///
    /// No such item or component, or the text does not read.
    fn written_item(&self, text: &str) -> Result<Vec<u8>, String>;

    /// Whether the one item packed in `item` passes the item predicate. No bytes only reads
    /// the predicate and gives `false`.
    ///
    /// # Errors
    ///
    /// The predicate or the item does not read.
    fn item_matches(&self, predicate: &str, item: &[u8]) -> Result<bool, String>;
}
