//! `orewyn:block-behaviour/api`: how blocks are placed, react to their neighbours and break.
//!
//! The contract is shared and routed by block: several providers may be linked, and each answers
//! for the blocks it claims. The kernel owns the changes; a provider only reads the world through
//! [`BlockView`] and returns states. The first-party provider is `vanilla:blocks` (`orewyn_vanilla::blocks`).

use crate::prelude::*;
use crate::ticks::{Reaction, TickPriority, TickRandom};

/// A block position `[x, y, z]`.
pub type Pos = [i32; 3];

/// A side of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs, reason = "the names are the sides")]
pub enum Side {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Side {
    /// The order in which vanilla sends neighbour changes (`NeighborUpdater.UPDATE_ORDER`).
    pub const NEIGHBOUR_ORDER: [Self; 6] = [
        Self::West,
        Self::East,
        Self::Down,
        Self::Up,
        Self::North,
        Self::South,
    ];

    /// The order in which vanilla sends shape updates (`UPDATE_SHAPE_ORDER`).
    pub const SHAPE_ORDER: [Self; 6] = [
        Self::West,
        Self::East,
        Self::North,
        Self::South,
        Self::Down,
        Self::Up,
    ];

    /// The other side.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Down => Self::Up,
            Self::Up => Self::Down,
            Self::North => Self::South,
            Self::South => Self::North,
            Self::West => Self::East,
            Self::East => Self::West,
        }
    }

    /// The position next to `[x, y, z]` on this side.
    #[must_use]
    pub const fn from(self, [x, y, z]: Pos) -> Pos {
        match self {
            Self::Down => [x, y.saturating_sub(1), z],
            Self::Up => [x, y.saturating_add(1), z],
            Self::North => [x, y, z.saturating_sub(1)],
            Self::South => [x, y, z.saturating_add(1)],
            Self::West => [x.saturating_sub(1), y, z],
            Self::East => [x.saturating_add(1), y, z],
        }
    }
}

/// What a provider reads of the world.
pub trait BlockView {
    /// The block state at a position, or `None` outside the loaded, buildable world.
    fn state(&self, pos: Pos) -> Option<u32>;

    /// The stored sky light and block light at a position, or `None` where nothing is lit.
    fn light(&self, _pos: Pos) -> Option<(u8, u8)> {
        None
    }

    /// How much the time of day takes off sky light.
    fn sky_darken(&self) -> u8 {
        0
    }
}

/// A player using an item that places blocks.
#[derive(Debug, Clone, Copy)]
pub struct Placement<'a> {
    /// The item, such as `minecraft:torch`.
    pub item: &'a str,
    /// The block that was clicked.
    pub against: Pos,
    /// The clicked side.
    pub face: Side,
    /// Where on the clicked block, from its lowest corner.
    pub cursor: [f32; 3],
    /// Where the player looks, in degrees.
    pub yaw: f32,
    /// Degrees up (negative) or down (positive).
    pub pitch: f32,
}

/// What an item does when it is used on a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placed {
    /// The provider does not know the item; the next one is asked.
    NotMine,
    /// The item places blocks, but not here.
    Refused,
    /// The states to set, the block that the player placed first.
    Blocks(Vec<(Pos, u32)>),
}

/// What the kernel needs to know about a block state.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent facts of a block state"
)]
pub struct Traits {
    /// Vanilla's destroy speed; negative for a block that cannot be broken.
    pub hardness: f32,
    /// Whether vanilla needs the right tool to harvest it, which makes the empty hand slower.
    pub needs_tool: bool,
    /// Whether it fills its whole block, so a player cannot stand in it.
    pub full_cube: bool,
    /// Blocks motion, for the ocean floor heightmap.
    pub blocks_motion: bool,
    /// Holds a fluid.
    pub fluid: bool,
    /// Is leaves.
    pub leaves: bool,
}

/// The typed form of `orewyn:block-behaviour/api`.
pub trait BlockBehaviour: Send + Sync {
    /// Whether this provider answers for the block, such as `minecraft:oak_stairs`.
    fn claims(&self, block: &str) -> bool;

    /// The states that using an item places.
    fn place(&self, view: &dyn BlockView, placement: &Placement<'_>) -> Placed;

    /// Vanilla's `updateShape`: the state of the block at `pos` after its neighbour on `side`
    /// changed to `neighbour`. Air means that the block breaks.
    fn update_shape(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        side: Side,
        neighbour: u32,
    ) -> u32;

    /// Vanilla's `neighborChanged`, after a neighbour at `source` changed. Returns the new state
    /// of the block at `pos`, if it changes. Fluids and redstone plug in here.
    fn neighbour_changed(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _state: u32,
        _source: Pos,
    ) -> Option<u32> {
        None
    }

    /// Vanilla's `onPlace` and the scheduling that follows a neighbour change: called for a
    /// block that was set, or told that a neighbour changed. A block that wants a scheduled
    /// tick returns its delay and priority; a tick that already waits is not added twice.
    fn tick_after_update(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _state: u32,
    ) -> Option<(u32, TickPriority)> {
        None
    }

    /// The scheduled tick of the block at `pos` is due.
    fn scheduled_tick(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _state: u32,
        _random: &mut TickRandom,
    ) -> Reaction {
        Reaction::default()
    }

    /// Whether random ticks can reach this state. The kernel asks once for each state.
    fn ticks_randomly(&self, _state: u32) -> bool {
        false
    }

    /// A random tick picked the block at `pos`, whose state ticks randomly.
    fn random_tick(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _state: u32,
        _random: &mut TickRandom,
    ) -> Reaction {
        Reaction::default()
    }

    /// What the kernel needs to know about a state that this provider claims.
    fn traits(&self, state: u32) -> Traits;
}
