//! `orewyn:block-behaviour/api`: how blocks are placed, react to their neighbours and break.
//!
//! The contract is shared and routed by block: several providers may be linked, and each answers
//! for the blocks it claims. The kernel owns the changes; a provider only reads the world through
//! [`BlockView`] and returns states. The first-party provider is `vanilla:blocks` (`orewyn_vanilla::blocks`).

use crate::ticks::{Reaction, TickPriority, TickRandom};

mod placement;
mod use_item;

pub use placement::{Placed, Placement};
pub use use_item::{BlockUse, Held, ItemUse, Used};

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

    /// The stored sky light and block light at a position, or `None` where neither is known.
    fn light(&self, _pos: Pos) -> Option<(u8, u8)> {
        None
    }

    /// How much the time of day darkens the sky light, 0 to 11.
    fn sky_darken(&self) -> u8 {
        0
    }

    /// The dimension type of the world, such as `minecraft:the_end`.
    fn dimension_type(&self) -> &str {
        crate::DimensionType::OVERWORLD
    }

    /// The biome ID at a position, or `None` outside the loaded world.
    fn biome(&self, _pos: Pos) -> Option<u32> {
        None
    }
}

/// What the kernel needs to know about a block state.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts of a block state"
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
    /// Another block can be placed into it, as into air or tall grass.
    pub replaceable: bool,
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

    /// The fluid of a state, as fluid ticks name it, such as `minecraft:flowing_water`.
    /// A waterlogged block holds `minecraft:water`.
    fn fluid_of(&self, _state: u32) -> Option<&'static str> {
        None
    }

    /// Like [`Self::tick_after_update`], for the fluid at `pos`: called for every state that
    /// [`Self::fluid_of`] names.
    fn fluid_tick_after_update(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _state: u32,
    ) -> Option<(u32, TickPriority)> {
        None
    }

    /// The scheduled tick of the fluid at `pos` is due.
    fn fluid_tick(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _state: u32,
        _random: &mut TickRandom,
    ) -> Reaction {
        Reaction::default()
    }

    /// A player clicks a block of this provider, such as a door or a cauldron: vanilla's
    /// `useItemOn` and `useWithoutItem`. Asked after containers open and before
    /// [`Self::use_item`] and [`Self::place`]; not when the player sneaks with an item in hand.
    fn use_block(
        &self,
        _view: &dyn BlockView,
        _used: &BlockUse<'_>,
        _random: &mut TickRandom,
    ) -> Used {
        Used::NotMine
    }

    /// A player uses an item: on a block, such as bone meal, or in the air at what it looks
    /// at, such as a bucket. Asked before [`Self::place`] when a block was clicked.
    fn use_item(
        &self,
        _view: &dyn BlockView,
        _used: &ItemUse<'_>,
        _random: &mut TickRandom,
    ) -> Used {
        Used::NotMine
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
