//! The bees in the block entity of a hive, under vanilla's `bees` key.

use orewyn_shared::world::SavedEntity;

/// A bee that is in a hive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occupant {
    /// The entity as network NBT.
    pub bee: Vec<u8>,
    /// The ticks that it has been inside.
    pub ticks: u32,
    /// The ticks after which it comes out.
    pub min_ticks: u32,
}

/// Reading and writing what a hive holds.
pub trait HiveFormat {
    /// The bees of the block entity of a hive.
    fn occupants(&self, nbt: &[u8]) -> Vec<Occupant>;

    /// Whether the components of an item keep bees.
    fn keeps_bees(&self, components: &[u8]) -> bool;

    /// The block entity `old` of a hive with these bees.
    fn with_occupants(&self, old: &[u8], occupants: &[Occupant]) -> Vec<u8>;

    /// A bee as a hive keeps it, with whether it carries nectar. `None` if it cannot be
    /// written.
    fn stow_bee(&self, bee: &SavedEntity, nectar: bool) -> Option<Vec<u8>>;

    /// The entity of a bee that a hive kept, at `position` and with `uuid`, and whether it
    /// carries nectar.
    fn unstow_bee(
        &self,
        bee: &[u8],
        position: [f64; 3],
        uuid: [u8; 16],
    ) -> Option<(SavedEntity, bool)>;
}
