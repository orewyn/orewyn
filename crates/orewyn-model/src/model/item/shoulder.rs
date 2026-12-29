//! The entities on a player's shoulders, under vanilla's `ShoulderEntityLeft` and
//! `ShoulderEntityRight`.

use orewyn_shared::world::SavedEntity;

/// Reading and writing what sits on a shoulder, each the network NBT of an entity.
pub trait ShoulderFormat {
    /// An entity as a shoulder keeps it. `None` if it cannot be written.
    fn stow_rider(&self, rider: &SavedEntity) -> Option<Vec<u8>>;

    /// The entity that a shoulder kept, at `position` and at rest. `None` if it cannot be
    /// read.
    fn unstow_rider(&self, rider: &[u8], position: [f64; 3]) -> Option<SavedEntity>;

    /// The variant of the parrot that a shoulder keeps, which clients draw; `None` for
    /// an entity of another type.
    fn parrot_variant(&self, rider: &[u8]) -> Option<u32>;
}
