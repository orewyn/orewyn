//! What is saved of an entity that a plugin spawned.

use alloc::string::String;
use alloc::vec::Vec;

/// The plugin that an entity is of.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedOwner {
    /// The plugin ID.
    pub plugin: String,
    /// The plugin's number for the entity.
    pub number: u32,
    /// Its components: ID, schema version and row.
    pub components: Vec<(String, u32, Vec<u8>)>,
    /// The body that the core runs, for a mob that has one.
    pub body: Option<MobBody>,
}

/// The most health of a body, as vanilla's `max_health` attribute.
pub const MAX_BODY_HEALTH: f32 = 1024.0;

/// What can be hurt of a mob that a plugin spawned
/// (ADR-0560).
#[derive(Debug, Clone, Default)]
pub struct MobBody {
    /// Its health when nothing hurts it.
    pub health: f32,
    /// The loot table that it drops at its death, such as `minecraft:entities/cow`. It is empty for
    /// none.
    pub loot: String,
}

/// By the bits of the health.
impl PartialEq for MobBody {
    fn eq(&self, other: &Self) -> bool {
        self.health.to_bits() == other.health.to_bits() && self.loot == other.loot
    }
}

impl Eq for MobBody {}
