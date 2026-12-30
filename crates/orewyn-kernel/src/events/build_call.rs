//! What the events of a player's blocks carry.

use orewyn_shared::world::behaviour::Pos;

use orewyn_contracts::contracts::Handle;

use crate::model::Face;

/// What a player is about to do to blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildAct {
    /// `orewyn:player/break-block`.
    Break {
        /// The block that was dug.
        block: Pos,
        /// The ID of the held item.
        tool: Option<String>,
        /// What the blocks drop: each item and how many.
        drops: Vec<(String, u32)>,
        /// The experience points that the blocks give.
        experience: u32,
    },
    /// `orewyn:player/place-block`.
    Place {
        /// The block that was clicked.
        against: Pos,
        /// The ID of the held item.
        item: String,
    },
    /// `orewyn:player/use-bucket`.
    Bucket {
        /// The ID of the bucket.
        item: String,
    },
    /// `orewyn:player/use-item-on-block`. It changes no block of its own.
    ItemOnBlock {
        /// The block that was clicked.
        block: Pos,
        /// The side that was clicked.
        face: Face,
        /// Where on the block, as the bits of each `f32`.
        cursor: [u32; 3],
        /// The ID of the held item.
        item: String,
        /// The ID of the clicked block.
        block_id: String,
    },
    /// `orewyn:player/ignite`.
    Ignite {
        /// The ID of the held item.
        item: String,
    },
}

/// What one of these events carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildCall {
    /// Who builds.
    pub player: Handle,
    /// Each block that changes: where, the state it has and the state it gets.
    pub updates: Vec<(Pos, u32, u32)>,
    /// Breaking or placing.
    pub act: BuildAct,
    /// Which of the things that the kernel holds back this is.
    pub(crate) ticket: u64,
}

/// An element of the `drops` field: `<item> <count>`.
pub(crate) fn drop_element(item: &str, count: u32) -> String {
    format!("{item} {count}")
}
