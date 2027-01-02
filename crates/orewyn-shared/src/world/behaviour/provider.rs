//! The contract that a provider of block behaviour implements.

use crate::world::prelude::*;
use crate::world::ticks::{Reaction, TickPriority, TickRandom};

use super::{
    BlockUse, BlockView, Builds, Dispensed, Effect, Fall, ItemUse, Landing, Lid, Lightning,
    LiveBlocks, Placed, Placement, Pos, Side, Sound, Stamps, TakesHits, Traits, Used,
};

/// What the sky drops on a block.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Falls {
    /// Nothing: it is dry, or the biome has neither rain nor snow.
    #[default]
    Nothing,
    /// Rain.
    Rain,
    /// Snow.
    Snow,
}

/// The typed form of `orewyn:block-behaviour/api`.
pub trait BlockBehaviour: Builds + Stamps + TakesHits + Send + Sync {
    /// Whether this provider answers for the block, such as `minecraft:oak_stairs`.
    fn claims(&self, block: &str) -> bool;

    /// Whether a state never answers an update: [`Self::neighbour_changed`],
    /// [`Self::update_shape`] and the ticks after an update do nothing for it, and it has no
    /// live hook. Such as air, which is most of what is around a changed block. The kernel
    /// asks once for each state.
    fn is_inert(&self, _state: u32) -> bool {
        false
    }

    /// The states that using an item places.
    fn place(&self, view: &dyn BlockView, placement: &Placement<'_>) -> Placed;

    /// The state of the block at `pos` after its neighbour on `side` changed to `neighbour`. Air
    /// means that the block breaks.
    fn update_shape(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        side: Side,
        neighbour: u32,
    ) -> u32;

    /// Called after the block at `pos` was set. It returns the blocks to set at once, in order,
    /// such as lava that turns to stone and water a sponge takes up.
    fn on_place(&self, _view: &dyn BlockView, _pos: Pos, _state: u32) -> Vec<(Pos, u32)> {
        Vec::new()
    }

    /// Called after a neighbour at `source` changed. Returns the blocks to set, in order. Fluids
    /// and redstone plug in here.
    fn neighbour_changed(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _state: u32,
        _source: Pos,
    ) -> Vec<(Pos, u32)> {
        Vec::new()
    }

    /// Scheduling after a block was set or told of a neighbour change: the delay and priority of
    /// the tick that it wants. A waiting tick is not added twice.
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

    /// The fluid of a state as fluid ticks name it, such as `minecraft:water`, flowing or not.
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

    /// A player clicks a block, such as a door. It is asked after containers and before
    /// [`Self::use_item`]. It is not asked when the player sneaks with an item.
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

    /// What the sky drops on the block at a position now.
    fn falls_at(&self, _view: &dyn BlockView, _pos: Pos) -> Falls {
        Falls::Nothing
    }

    /// One weather tick of a column, at the first block above everything that
    /// blocks motion or holds a fluid: ice, snow and what rain fills.
    fn weather_tick(&self, _view: &dyn BlockView, _top: Pos, _random: &mut TickRandom) -> Reaction {
        Reaction::default()
    }

    /// What a lightning bolt does at `pos`.
    fn lightning(
        &self,
        _view: &dyn BlockView,
        _pos: Pos,
        _what: Lightning,
        _random: &mut TickRandom,
    ) -> Reaction {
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

    /// The step of a falling block of this provider after it moved.
    fn land(&self, _view: &dyn BlockView, _fall: &Fall, _random: &mut TickRandom) -> Landing {
        Landing::Fly
    }

    /// What a gust of wind does to the block at `pos`, such as blowing out a candle.
    fn blown(&self, _view: &dyn BlockView, _pos: Pos, _state: u32) -> Reaction {
        Reaction::default()
    }

    /// What the state takes from an explosion's ray. `None` is for air, which takes nothing.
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

    /// The fire an explosion can leave at `pos`: only in air above something solid.
    fn explosion_fire(&self, _view: &dyn BlockView, _pos: Pos) -> Option<u32> {
        None
    }

    /// The part of its speed a falling block keeps in `state`, such as a cobweb.
    fn slows_fall(&self, _state: u32) -> Option<f64> {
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

    /// Whether a neighbour update that turns `old` into `new` forms a block (`block/form`).
    fn forms(&self, _old: u32, _new: u32) -> bool {
        false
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
