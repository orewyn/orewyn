//! The data of an entity, a player or a block as vanilla writes it, for what reads it in the
//! running world, such as an `nbt` part of a book. Each is the network NBT of a compound.

use orewyn_shared::world::{BlockRegistry, SavedBoat, SavedEntity, SavedFall, SavedPlaced};
use uuid::Uuid;

use crate::model::SavedPlayer;

/// Writes what the kernel holds as vanilla's NBT.
pub trait DataFormat {
    /// An entity and its riders, without the keys that only Orewyn keeps; `health` is what a
    /// mob has, which a save leaves out while it is not hurt. `None` if it cannot be written.
    fn entity_data(&self, entity: &SavedEntity, health: Option<f32>) -> Option<Vec<u8>>;

    /// The entity of such a compound, which `old` gives what it leaves out: its type, its
    /// riders and what only Orewyn keeps. `None` when no entity can be read from it.
    fn entity_of_data(&self, old: &SavedEntity, data: &[u8]) -> Option<SavedEntity>;

    /// An armour stand, frame, painting, crystal or cushion, without `id` and the keys that
    /// only Orewyn keeps. `None` if it cannot be written.
    fn placed_data(&self, placed: &SavedPlaced) -> Option<Vec<u8>>;

    /// The placed entity of such a compound, of the type and UUID of `old`, with what plugins
    /// store on `old`. `None` when none can be read from it.
    fn placed_of_data(&self, old: &SavedPlaced, data: &[u8]) -> Option<SavedPlaced>;

    /// A boat, with `uuid`, which clients and plugins know it by, and without `id`.
    fn boat_data(&self, boat: &SavedBoat, uuid: Uuid) -> Option<Vec<u8>>;

    /// The boat of such a compound, of the type, saved UUID and leash of `old`. `None` when
    /// none can be read from it.
    fn boat_of_data(&self, old: &SavedBoat, data: &[u8]) -> Option<SavedBoat>;

    /// A falling block or primed TNT, with `uuid`, which clients and plugins know it by,
    /// and without `id`. `None` if it cannot be written.
    fn fall_data(&self, blocks: &BlockRegistry, fall: &SavedFall, uuid: Uuid) -> Option<Vec<u8>>;

    /// The falling block or TNT of such a compound, of the type and saved UUID of `old`.
    /// `None` when none can be read from it.
    fn fall_of_data(
        &self,
        blocks: &BlockRegistry,
        old: &SavedFall,
        data: &[u8],
    ) -> Option<SavedFall>;

    /// A player, with `UUID` and `SelectedItem`.
    fn player_data(&self, player: &SavedPlayer, uuid: Uuid) -> Vec<u8>;

    /// A block entity with its position; `None` for bytes that are no compound.
    fn block_entity_data(&self, block_entity: &[u8], position: [i32; 3]) -> Option<Vec<u8>>;
}
