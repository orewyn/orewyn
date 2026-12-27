//! What a stored display or interaction entity shows, and what a click leaves on an
//! interaction ([ADR-0466](../../../../docs/adr/ADR-0466-loaded-displays-are-shown.md)).

use orewyn_shared::world::BlockRegistry;
use uuid::Uuid;

use super::Metadata;
use super::item::ItemTable;

/// Whether this type, without `minecraft:`, is a display or an interaction entity, which
/// the kernel runs although another program wrote it.
#[must_use]
pub fn is_display_or_interaction(kind: &str) -> bool {
    matches!(
        kind,
        "block_display" | "item_display" | "text_display" | "interaction"
    )
}

/// Reads and writes the NBT of display and interaction entities.
pub trait DisplayFormat {
    /// The synchronised data of the network NBT `nbt` of an entity of the type `kind`,
    /// without `minecraft:`. Empty for every other type. A block or an item that `blocks`
    /// or `items` does not have is left out. The name of the entity is not part of it.
    fn display(
        &self,
        items: &ItemTable,
        blocks: Option<&BlockRegistry>,
        kind: &str,
        nbt: &[u8],
    ) -> Vec<Metadata>;

    /// The network NBT of an interaction entity after `player` hit it (`attack`) or used
    /// it, at the game time `time`.
    fn clicked(&self, nbt: &[u8], attack: bool, player: Uuid, time: u64) -> Vec<u8>;
}
