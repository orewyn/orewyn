//! The data of an entity, a player or a block as vanilla writes it, for what reads it in the
//! running world, such as an `nbt` part of a book. Each is the network NBT of a compound.

use orewyn_shared::world::SavedEntity;
use uuid::Uuid;

use crate::model::SavedPlayer;

/// Writes what the kernel holds as vanilla's NBT.
pub trait DataFormat {
    /// An entity and its riders, without the keys that only orewyn keeps; `health` is what a
    /// mob has, which a save leaves out while it is not hurt. `None` if it cannot be written.
    fn entity_data(&self, entity: &SavedEntity, health: Option<f32>) -> Option<Vec<u8>>;

    /// The entity of such a compound, which `old` gives what it leaves out: its type, its
    /// riders and what only orewyn keeps. `None` when no entity can be read from it.
    fn entity_of_data(&self, old: &SavedEntity, data: &[u8]) -> Option<SavedEntity>;

    /// A player, with `UUID` and `SelectedItem`.
    fn player_data(&self, player: &SavedPlayer, uuid: Uuid) -> Vec<u8>;

    /// A block entity with its position; `None` for bytes that are no compound.
    fn block_entity_data(&self, block_entity: &[u8], position: [i32; 3]) -> Option<Vec<u8>>;
}
