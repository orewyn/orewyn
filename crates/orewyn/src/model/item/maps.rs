//! The saved maps that a cartography table copies, scales and locks.

use std::fmt::Debug;

use super::ItemStack;

/// What a cartography table changes of a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapChange {
    /// One step further out, which starts the drawing again.
    Scale,
    /// The drawing never changes again.
    Lock,
}

/// A map that a taken output needs saved: `from` with `change`, under the ID `id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewMap {
    /// The new map's ID.
    pub id: i32,
    /// The map that it comes from.
    pub from: i32,
    /// What is different.
    pub change: MapChange,
}

/// The maps of a save. Storage keeps them and reads the components of a map item, so the
/// kernel reads no NBT.
pub trait Maps: Debug + Send + Sync {
    /// Whether the save has data for the map that `map` carries.
    fn saved(&self, map: &ItemStack) -> bool;

    /// One `map` marked with `change`, as the output slot shows it. `None` if the map has no
    /// saved data or cannot change so.
    fn offer(&self, map: &ItemStack, change: MapChange) -> Option<ItemStack>;

    /// An offered stack as a player takes it: unmarked, with the ID of a new map. `ahead`
    /// counts the new maps of the same click that are not saved yet. Saves nothing.
    fn take(&self, offered: &ItemStack, ahead: usize) -> Option<(ItemStack, NewMap)>;

    /// Saves the maps of one click.
    ///
    /// # Errors
    ///
    /// When a map cannot be read or written.
    fn save(&self, maps: &[NewMap]) -> Result<(), String>;
}
