//! The changes that plugins ask for.

use loam_model::Text;

use super::ClientOp;
use crate::chunks::{BlockWrite, CopyRequest};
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
    /// Set blocks of a world.
    SetBlocks {
        /// The world ID.
        world: String,
        /// The positions and states.
        writes: Vec<BlockWrite>,
    },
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
    },
    /// A system message for a player.
    Message {
        /// The player.
        entity: EntityId,
        /// The text.
        text: Text,
    },
    /// A change of a player's client: kick, teleport, game mode, abilities.
    Client {
        /// The player.
        entity: EntityId,
        /// The change.
        op: ClientOp,
    },
}
