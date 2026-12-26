//! Blocks that one player's client shows and the world does not have
//! ([ADR-0365](../../docs/adr/ADR-0365-plugins-show-fake-blocks.md)).

use crate::model::{ChunkChange, Text};

/// What one position shows instead of the block of the world.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Fake {
    /// The block state ID.
    pub state: u32,
    /// The text, for a sign.
    pub sign: Option<Box<FakeSign>>,
}

/// The text of a sign.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FakeSign {
    /// A hanging sign, which has a block entity type of its own.
    pub hanging: bool,
    /// The front, then the back.
    pub sides: [SignSide; 2],
}

/// One side of a sign.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SignSide {
    /// The four lines, top first.
    pub lines: [Text; 4],
    /// A dye name such as `black` or `light_blue`.
    pub color: String,
    /// Whether the letters glow.
    pub glowing: bool,
}

/// What changes about the fake blocks of one player.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct FakeBlocks {
    /// The positions that show something else from now on.
    pub shown: Vec<([i32; 3], Fake)>,
    /// The positions that show the block of the world again.
    pub cleared: Vec<[i32; 3]>,
    /// What the world has at the cleared positions of loaded chunks.
    pub restored: Vec<ChunkChange>,
}

impl FakeBlocks {
    /// Whether nothing changes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shown.is_empty() && self.cleared.is_empty()
    }
}
