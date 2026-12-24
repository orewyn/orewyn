//! `orewyn:block-behaviour/api`: how blocks are placed, react to their neighbours and break.
//!
//! The contract is shared and routed by block: several providers may be linked, and each answers
//! for the blocks it claims. The kernel owns the changes; a provider only reads the world through
//! [`BlockView`] and returns states. The first-party provider is `vanilla:blocks` (`orewyn::vanilla::blocks`).

use crate::world::prelude::*;
use crate::world::ticks::{Reaction, TickPriority, TickRandom};

mod effects;
mod fall;
mod placement;
mod traits;
mod use_item;
mod view;

pub use effects::{BONE_MEAL, BREAK, END_PORTAL, EYE, Effect, FIZZ, Lid, Sound, TRAVEL, Vary};
pub use fall::{Fall, Landing};
pub use placement::{Placed, Placement};
pub use traits::Traits;
pub use use_item::{BlockUse, Held, ItemUse, Used};
pub use view::BlockView;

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

    /// Vanilla's `onPlace`, after the block at `pos` was set. Returns the blocks to set at
    /// once, in order: lava that lands next to water turns to stone, and a sponge takes up
    /// the water around it.
    fn on_place(&self, _view: &dyn BlockView, _pos: Pos, _state: u32) -> Vec<(Pos, u32)> {
        Vec::new()
    }

    /// Vanilla's `neighborChanged`, after a neighbour at `source` changed. Returns the blocks to set,
    /// in order. Fluids and redstone plug in here.
    fn neighbour_changed(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _state: u32,
        _source: Pos,
    ) -> Vec<(Pos, u32)> {
        Vec::new()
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

    /// A falling block of this provider has moved: vanilla's `FallingBlockEntity.tick` after
    /// the move.
    fn land(&self, _view: &dyn BlockView, _fall: &Fall, _random: &mut TickRandom) -> Landing {
        Landing::Fly
    }

    /// The part of its speed that a falling block keeps in the block `state`, such as a
    /// cobweb; `None` where nothing holds it.
    fn slows_fall(&self, _state: u32) -> Option<f64> {
        None
    }

    /// The place sound of a state.
    fn place_sound(&self, _state: u32) -> Option<Sound> {
        None
    }

    /// What players hear of a block that changes from `old` to `new` by a click, a tick or
    /// redstone, such as a door that opens. Not asked for blocks that are placed or broken.
    fn change_effect(&self, _old: u32, _new: u32) -> Option<Effect> {
        None
    }

    /// What players see and hear when a neighbour change breaks the block of `state`.
    fn break_effect(&self, state: u32) -> Option<Effect> {
        Effect::broken(state)
    }

    /// What a container does when its screen opens or closes.
    fn lid(&self, _state: u32, _open: bool) -> Option<Lid> {
        None
    }

    /// What the kernel needs to know of a claimed state.
    fn traits(&self, state: u32) -> Traits;
}
