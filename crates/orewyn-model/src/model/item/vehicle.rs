//! The vehicle that leaves with a player, under vanilla's `RootVehicle`.

use orewyn_shared::world::{SavedBoat, SavedCart, SavedEntity};

/// A vehicle as chunk data holds it, with who sits on it.
#[derive(Debug, Clone)]
pub enum SavedVehicle {
    /// A boat or a raft.
    Boat(Box<SavedBoat>),
    /// A minecart.
    Cart(Box<SavedCart>),
    /// A mob or another entity.
    Entity(Box<SavedEntity>),
}

/// Reading and writing a vehicle as the network NBT of an entity.
pub trait VehicleFormat {
    /// The vehicle as a player file keeps it, and its UUID: the one it has, else
    /// `fallback`. `None` if it cannot be written.
    fn stow_vehicle(
        &self,
        vehicle: &SavedVehicle,
        fallback: [u8; 16],
    ) -> Option<(Vec<u8>, [u8; 16])>;

    /// The vehicle that a player file kept, and its UUID. `None` if it cannot be read.
    fn unstow_vehicle(&self, nbt: &[u8]) -> Option<(SavedVehicle, [u8; 16])>;
}
