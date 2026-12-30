//! The treasure and explorer maps of loot: the `exploration_map` function.

use crate::world::BlockPos;

/// Makes the maps that a loot table asks for.
pub trait Explore: core::fmt::Debug {
    /// A new map at `zoom` of the nearest structure in the tag `destination`, such as
    /// `minecraft:on_treasure_maps`. `None` is where there is none, or no map was made.
    fn map(&self, destination: &str, zoom: i32) -> Option<Explored>;
}

/// A map that was made, and what it points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Explored {
    /// The ID of the map.
    pub map: i32,
    /// Where the structure is. `y` is 0.
    pub at: BlockPos,
}
