//! What some entities have besides the rest.

use orewyn_shared::world::SavedEntity;
use orewyn_shared::world::spawning::Category;

/// The part of a loaded entity that the kernel only keeps.
#[derive(Debug, Clone, Default)]
pub(crate) struct Kept {
    /// The entity as network NBT.
    pub nbt: Vec<u8>,
    /// The riders that the kernel does not run.
    pub passengers: Vec<SavedEntity>,
}

/// A mob that the spawn cycle spawned: it counts towards the caps and may despawn. Those
/// that plugins and operators spawn by a call or a command stay.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Natural {
    pub width: f64,
    pub height: f64,
    /// The category of a plugin mob; `None` takes the one of its type.
    pub category: Option<Category>,
    /// Ticks since it spawned, while its place was simulated.
    pub age: u32,
    /// Ticks since a player was last near.
    pub idle: u32,
}
