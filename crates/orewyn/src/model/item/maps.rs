//! The maps of a save, and what the items that show them carry.

use std::fmt::Debug;
use std::sync::Arc;

use super::{ItemKind, ItemStack};
use crate::model::map::MapData;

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

/// What a cartography table asks about maps.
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

/// A marker that a map item itself asks for, such as the target of an explorer map.
#[derive(Debug, Clone, PartialEq)]
pub struct MapTarget {
    /// Names the marker among those of the map.
    pub key: String,
    /// The map decoration type.
    pub kind: String,
    /// Block x.
    pub x: f64,
    /// Block z.
    pub z: f64,
    /// Degrees.
    pub rotation: f32,
}

/// Where maps are kept, and what a map item carries. Storage keeps them and reads and writes
/// the components, so the kernel reads no NBT.
pub trait MapStore: Debug + Send + Sync {
    /// The data of the map `id`, `None` if the save has none.
    ///
    /// # Errors
    ///
    /// When the map cannot be read.
    fn read(&self, id: i32) -> Result<Option<MapData>, String>;

    /// Writes the data of the map `id` and counts `id` as used.
    ///
    /// # Errors
    ///
    /// When it cannot be written.
    fn write(&self, id: i32, map: &MapData) -> Result<(), String>;

    /// The highest ID in use; -1 for a save without maps.
    ///
    /// # Errors
    ///
    /// When it cannot be read.
    fn last_id(&self) -> Result<i32, String>;

    /// Whether new maps and drawings are kept.
    fn writable(&self) -> bool;

    /// The ID of the map that a stack shows.
    fn map_id(&self, stack: &ItemStack) -> Option<i32>;

    /// The change that an offered output of a cartography table is marked with.
    fn mark(&self, stack: &ItemStack) -> Option<MapChange>;

    /// `count` items of `kind` with the components of `base`, showing the map `id`, marked
    /// with `mark`.
    fn stamped(
        &self,
        kind: &Arc<ItemKind>,
        count: u8,
        base: &ItemStack,
        id: i32,
        mark: Option<MapChange>,
    ) -> Option<ItemStack>;

    /// The markers that the stack asks its map to show.
    fn targets(&self, stack: &ItemStack) -> Vec<MapTarget>;
}
