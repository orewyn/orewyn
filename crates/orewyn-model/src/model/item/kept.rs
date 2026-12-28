//! What a broken block keeps of its block entity, such as the patterns of a banner.

use super::{ItemStack, ItemTable};

/// Turns the NBT of a block entity into what the item of its block keeps.
pub trait KeptFormat {
    /// `original` after an item modifier made it `item`, `count` and the `components` as
    /// JSON. A component that the JSON says as before keeps its NBT types. `None` when
    /// nothing is left.
    fn changed_stack(
        &self,
        table: &ItemTable,
        original: &ItemStack,
        item: &str,
        count: i32,
        components: &str,
    ) -> Option<ItemStack>;

    /// The components that the block entity `nbt` gives the item of its block: as network
    /// NBT, and as the JSON object in the form of vanilla's codecs that a loot table reads.
    fn entity_components(&self, table: &ItemTable, nbt: &[u8]) -> (Vec<u8>, String);

    /// The components `rolled` by a loot table, with each one that it shares with `kept`
    /// taken from `kept` as it is: JSON does not keep the types of NBT, such as the int
    /// array of a profile's ID.
    fn keep_exact(&self, rolled: &[u8], kept: &[u8]) -> Vec<u8>;
}
