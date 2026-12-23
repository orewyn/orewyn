//! The changes that plugins ask for.

use orewyn_model::Text;

use super::ClientOp;
use crate::chunks::CopyRequest;
use crate::store::EntityId;

/// A change that a plugin asked for. The kernel applies them after the
/// plugin calls of a tick, in the order asked.
#[derive(Debug)]
pub enum Op {
    /// A new temporary world.
    Create {
        /// Its ID.
        id: String,
        /// Its spawn point.
        spawn: (f64, f64, f64),
        /// What its chunks are made of.
        from: CopyRequest,
    },
    /// Blocks to set, from `host:blocks/write`: the world, positions with block state IDs, and
    /// whether the neighbours react.
    SetBlocks(String, Vec<([i32; 3], u32)>, bool),
    /// Put a copy back to its template.
    Reset {
        /// The world ID.
        world: String,
    },
    /// Save a copy as a new template.
    SaveTemplate {
        /// The world ID.
        world: String,
        /// The new template ID.
        id: String,
        /// Its folder.
        path: String,
    },
    /// End a temporary world.
    Unload {
        /// Its ID.
        id: String,
    },
    /// Move a player.
    Move {
        /// The player.
        entity: EntityId,
        /// The world ID.
        world: String,
        /// Where in it; `None` for the spawn point.
        at: Option<[f64; 3]>,
    },
    /// A system message for a player.
    Message {
        /// The player.
        entity: EntityId,
        /// The text.
        text: Text,
    },
    /// Spawn or change an NPC, or remove it.
    Npc {
        /// Which.
        key: super::NpcKey,
        /// The NPC; `None` removes it.
        npc: Option<orewyn_model::Npc>,
    },
    /// A change of a player's client: kick, teleport, game mode, abilities.
    Client {
        /// The player.
        entity: EntityId,
        /// The change.
        op: ClientOp,
    },
}
