//! What some entities have besides the rest.

use orewyn_shared::world::SavedEntity;
use orewyn_shared::world::spawning::Category;

use super::Entity;
use crate::model::stored_flag;

/// The part of a loaded entity that the kernel only keeps.
#[derive(Debug, Clone, Default)]
pub(crate) struct Kept {
    /// The entity as network NBT.
    pub nbt: Vec<u8>,
    /// The riders that the kernel does not run.
    pub passengers: Vec<SavedEntity>,
}

impl Entity {
    /// Keeps `nbt`, what storage, a command or an item says of it, and runs its `NoAI`.
    pub(super) fn keep(&mut self, nbt: Vec<u8>) {
        self.no_ai = stored_flag(&nbt, "NoAI") || self.stands_fast(&nbt);
        self.kept = Some(Box::new(Kept {
            nbt,
            passengers: Vec::new(),
        }));
    }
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
