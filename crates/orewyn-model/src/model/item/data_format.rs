//! The data of an entity or a player as vanilla writes it, for what reads it in the running
//! world, such as an `nbt` part of a book.

use orewyn_shared::world::SavedEntity;

use crate::model::SavedPlayer;
use crate::wire::NbtCompound;

/// Writes what the kernel holds as vanilla's NBT.
pub trait DataFormat {
    /// The compound of an entity and its riders, without the keys that only orewyn keeps;
    /// `None` if it cannot be written.
    fn entity_data(&self, entity: &SavedEntity) -> Option<NbtCompound>;

    /// The compound of a player, with `SelectedItem`.
    fn player_data(&self, player: &SavedPlayer) -> NbtCompound;
}
