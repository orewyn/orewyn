//! `orewyn:block-behaviour/api`: how blocks are placed, react to their neighbours and break.
//!
//! The contract is shared and routed by block. The kernel owns the changes; a provider reads the
//! world through [`BlockView`] and returns states. The first-party one is `orewyn::vanilla::blocks`.

use crate::world::prelude::*;
use crate::world::ticks::{Reaction, TickPriority, TickRandom};

mod effects;
mod fall;
mod level;
mod placement;
mod side;
mod traits;
mod use_item;
mod view;

pub use effects::{
    BONE_MEAL, BREAK, END_PORTAL, EYE, Effect, FIZZ, Lid, Signals, Sound, TRAVEL, Vary,
};
pub use fall::{Fall, Landing};
pub use level::{
    BlockLevel, Click, DETECTOR, Flags, LiveBlocks, Moving, Pistons, Pressing, PushReaction,
    Pushing, TorchToggles, TouchBox,
};
pub use placement::{Placed, Placement};
pub use side::Side;
pub use traits::Traits;
pub use use_item::{BlockUse, Dispensed, Held, ItemEdit, ItemFacts, ItemUse, Used};
pub use view::BlockView;

/// A block position `[x, y, z]`.
pub type Pos = [i32; 3];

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

    /// Vanilla's `onPlace`, after the block at `pos` was set: the blocks to set at once, in
    /// order, such as lava that turns to stone and water a sponge takes up.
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

    /// A dispenser uses `item` on the block in front of it, as vanilla's dispense behaviours
    /// do, such as a bucket of water.
    fn dispense(
        &self,
        _view: &dyn BlockView,
        _dispensed: &Dispensed<'_>,
        _random: &mut TickRandom,
    ) -> Used {
        Used::NotMine
    }

    /// Whether random ticks can reach this state. The kernel asks once for each state.
    fn ticks_randomly(&self, _state: u32) -> bool {
        false
    }

    /// Whether rain falls on the block at a position.
    fn rains_at(&self, _view: &dyn BlockView, _pos: Pos) -> bool {
        false
    }

    /// One weather tick of a column, at the first block above everything that
    /// blocks motion or holds a fluid: ice, snow and what rain fills.
    fn weather_tick(&self, _view: &dyn BlockView, _top: Pos, _random: &mut TickRandom) -> Reaction {
        Reaction::default()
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

    /// Vanilla's `FallingBlockEntity.tick` after a falling block of this provider moved.
    fn land(&self, _view: &dyn BlockView, _fall: &Fall, _random: &mut TickRandom) -> Landing {
        Landing::Fly
    }

    /// What a gust of wind does to the block at `pos`, such as blowing out a candle.
    fn blown(&self, _view: &dyn BlockView, _pos: Pos, _state: u32) -> Reaction {
        Reaction::default()
    }

    /// What the state takes from an explosion's ray; `None` for air, which takes nothing.
    fn blast_resistance(&self, _state: u32) -> Option<f32> {
        None
    }

    /// Whether the state is TNT: an explosion, fire or a redstone signal primes it.
    fn is_explosive(&self, _state: u32) -> bool {
        false
    }

    /// The sounds of TNT that is primed and of an explosion, in that order.
    fn explosion_sounds(&self) -> Option<[Sound; 2]> {
        None
    }

    /// The fire an explosion may leave at `pos`: only in air above something solid.
    fn explosion_fire(&self, _view: &dyn BlockView, _pos: Pos) -> Option<u32> {
        None
    }

    /// The part of its speed a falling block keeps in `state`, such as a cobweb.
    fn slows_fall(&self, _state: u32) -> Option<f64> {
        None
    }

    /// A survival player starts to dig the block at `pos`: what jumps away from a punch does.
    fn punched(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _random: &mut TickRandom,
    ) -> Option<Reaction> {
        None
    }

    /// A sound of a block that the kernel plays, by vanilla's name for it.
    fn named_sound(&self, _key: &str, _volume: f32, _pitch: f32) -> Option<Sound> {
        None
    }

    /// The place sound of a state.
    fn place_sound(&self, _state: u32) -> Option<Sound> {
        None
    }

    /// What players hear of a click, tick or redstone change, not of placing or breaking.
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

    /// The hooks of the blocks that change the world themselves, such as redstone.
    fn live(&self) -> Option<&dyn LiveBlocks> {
        None
    }

    /// What the kernel needs to know of a claimed state.
    fn traits(&self, state: u32) -> Traits;
}
