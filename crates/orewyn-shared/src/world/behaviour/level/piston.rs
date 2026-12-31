//! What a piston needs from the world: how a block is written and how a block reacts to a push. It
//! also needs the block that a piston moves.

use crate::world::behaviour::{Side, Sound};

/// The update flags of a block change, which say what a block change sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flags(u16);

impl Flags {
    /// Its neighbours are told (`UPDATE_NEIGHBORS`).
    pub const NEIGHBORS: Self = Self(1);
    /// The clients are told (`UPDATE_CLIENTS`). Shapes around it update.
    pub const SHAPES: Self = Self(2);
    /// The clients are told and nothing else: no neighbour or shape update.
    pub const QUIET: Self = Self(18);
    /// Vanilla flags 3: neighbour updates and shape updates.
    pub const ALL: Self = Self(3);
    /// No shape updates (`UPDATE_KNOWN_SHAPE`).
    pub const KNOWN_SHAPE: Self = Self(16);
    /// The hooks of the block that is set do not run (`UPDATE_SKIP_ON_PLACE`).
    pub const SKIP_ON_PLACE: Self = Self(512);
    /// What a strict load of a structure sets: clients are told and nothing else happens.
    pub const STRICT: Self = Self(2 | 16 | 512);
    /// A piston moved the block (`UPDATE_MOVE_BY_PISTON`).
    pub const MOVED: Self = Self(64);

    /// The flags of a number as vanilla writes it. Bits without a meaning here are kept.
    #[must_use]
    pub const fn new(bits: u16) -> Self {
        Self(bits)
    }

    /// Whether every flag of `other` is set.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

/// Vanilla's `PushReaction` of a block state.
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PushReaction {
    /// Pushed and pulled.
    #[default]
    PushPull,
    /// Pushed only.
    Push,
    /// Broken by a push.
    Popped,
    /// Stays.
    Immovable,
}

impl PushReaction {
    /// The reaction of a vanilla enum name in lower case.
    #[must_use]
    pub fn parse(name: &str) -> Self {
        match name {
            "push" => Self::Push,
            "popped" | "destroy" => Self::Popped,
            "immoveable" | "block" => Self::Immovable,
            _ => Self::PushPull,
        }
    }
}

/// How a block state meets a piston.
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pushing {
    /// Its reaction.
    pub reaction: PushReaction,
    /// It cannot be broken (destroy speed -1).
    pub fixed: bool,
    /// It has a block entity.
    pub block_entity: bool,
}

/// What players hear and see of pistons.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pistons {
    /// Extending and contracting.
    pub sounds: [Sound; 2],
    /// The IDs in the block registry of the plain and the sticky piston.
    pub blocks: [u32; 2],
}

/// The block entity of `minecraft:moving_piston`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moving {
    /// The state that moves.
    pub state: u32,
    /// The way the piston faces.
    pub facing: Side,
    /// Whether the piston extends.
    pub extending: bool,
    /// Whether this is the piston's own head or base.
    pub source: bool,
    /// The progress: 0, 0.5 or 1.
    pub progress: f32,
    /// The progress of the tick before, which vanilla saves.
    pub previous: f32,
    /// The game time of its last tick.
    pub ticked: u64,
}

impl Moving {
    /// A block that starts to move.
    #[must_use]
    pub const fn new(state: u32, facing: Side, extending: bool, source: bool) -> Self {
        Self {
            state,
            facing,
            extending,
            source,
            progress: 0.0,
            previous: 0.0,
            ticked: 0,
        }
    }
}
