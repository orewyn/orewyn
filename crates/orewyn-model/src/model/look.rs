//! What an entity in view is, and what one hangs on.

use std::sync::Arc;

use uuid::Uuid;

use super::{Metadata, NpcLook, Stance};

/// What an entity is.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum EntityLook {
    /// A player; the edge knows its profile.
    Player(Stance),
    /// An NPC.
    Npc(Arc<NpcLook>, Stance),
    /// Anything else, by its ID in `minecraft:entity_type`.
    Object {
        /// The type.
        kind: u16,
        /// The type's extra number of a spawn, such as the block state of a falling block.
        data: i32,
        /// The values that differ from the type's defaults.
        metadata: Vec<Metadata>,
    },
    /// An object whose spawn names the player that it belongs to, such as a fishing bobber.
    Owned {
        /// The type.
        kind: u16,
        /// The player.
        owner: Uuid,
        /// The values that differ from the type's defaults.
        metadata: Vec<Metadata>,
    },
}

/// An entity by what a client's ID for it comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Hooked {
    /// Anything that is no player, by kernel ID.
    Object(u64),
    /// A player.
    Player(Uuid),
}
