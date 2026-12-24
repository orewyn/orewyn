//! The chest minecarts that structures place: the one kind of entity that generation writes.

use super::{ChunkData, Region};

/// A chest minecart that a structure placed, with the loot table that fills it when it is
/// first opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestCart {
    /// The block of its rail.
    pub at: [i32; 3],
    /// The name of its loot table.
    pub loot_table: &'static str,
    /// The seed of its loot.
    pub seed: i64,
}

impl ChunkData {
    /// The chest minecarts of the chunk.
    #[must_use]
    pub fn chest_carts(&self) -> &[ChestCart] {
        &self.chest_carts
    }
}

impl Region {
    /// Adds a chest minecart to the chunk that holds its block. Nothing outside the region.
    pub fn add_chest_cart(&mut self, cart: ChestCart) {
        let [x, _, z] = cart.at;
        if let Some(chunk) = self.chunk_mut((x >> 4, z >> 4)) {
            chunk.chest_carts.push(cart);
        }
    }
}
