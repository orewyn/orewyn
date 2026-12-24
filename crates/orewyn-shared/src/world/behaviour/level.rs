//! Behaviour that changes the world from inside a hook, as redstone does: one block change
//! runs the hooks of others before it returns. A provider whose blocks work this way returns
//! [`LiveBlocks`] from [`super::BlockBehaviour::live`]; the kernel is the [`BlockLevel`] that
//! its hooks act on.

use crate::world::behaviour::{BlockView, Pos, Side};
use crate::world::ticks::TickPriority;

mod toggles;

pub use toggles::TorchToggles;

/// A box in a block, from its lowest corner, that an entity presses when it reaches into it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchBox {
    /// The corner of the smallest coordinates.
    pub min: [f64; 3],
    /// The corner of the largest coordinates.
    pub max: [f64; 3],
}

/// Which entities press a plate, a button or a tripwire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressing {
    /// Every entity.
    All,
    /// Living entities only.
    Living,
    /// Arrows only.
    Arrows,
    /// Minecarts only.
    Minecarts,
}

/// The world as a live block sees it (vanilla's `Level`). Changes apply before the call
/// returns; the updates they cause run depth first, in the order they were made.
pub trait BlockLevel: BlockView {
    /// Sets a block. With `neighbours` its neighbours are told (vanilla flags 3), without
    /// only the shapes of the blocks around it update (flags 2).
    fn set(&mut self, pos: Pos, state: u32, neighbours: bool);
    /// Breaks the block, which leaves air and tells the neighbours.
    fn destroy(&mut self, pos: Pos);
    /// Tells the neighbours of `pos` but `except` that the block of index `block` changed
    /// (`updateNeighborsAt`).
    fn update_neighbours(&mut self, pos: Pos, block: u32, except: Option<Side>);
    /// Tells the block at `pos` alone (`neighborChanged`).
    fn notify(&mut self, pos: Pos, block: u32);
    /// Queues a shape update of `pos` from its neighbour on `side`.
    fn shape_update(&mut self, pos: Pos, side: Side);
    /// Schedules a tick of the block at `pos`, `delay` ticks from now; a second one for it is
    /// ignored.
    fn schedule_tick(&mut self, pos: Pos, delay: u32, priority: TickPriority);
    /// Whether a tick for the block at `pos` is due in this tick and has not run yet.
    fn will_tick(&self, pos: Pos) -> bool;
    /// Whether a tick for the block at `pos` waits.
    fn has_tick(&self, pos: Pos) -> bool;
    /// The game time in ticks.
    fn game_time(&self) -> u64;
    /// The recent redstone torch toggles of this world.
    fn torch_toggles(&mut self) -> &mut TorchToggles;
    /// The signal of the contents of the container at `pos`, or `None` if it is none.
    fn container_signal(&self, pos: Pos) -> Option<u8>;
    /// The number of entities of a kind that touch `area` of the block at `pos`.
    fn entities_on(&self, pos: Pos, area: TouchBox, kind: Pressing) -> u32;
    /// The output that the comparator at `pos` stores; 0 for a new one.
    fn comparator_output(&self, pos: Pos) -> u8;
    /// Stores the output of the comparator at `pos`.
    fn set_comparator_output(&mut self, pos: Pos, output: u8);
}

/// The hooks of blocks that act on the world. Each takes the level and may change it.
pub trait LiveBlocks: Send + Sync {
    /// Whether the block of the state has hooks here.
    fn acts(&self, state: u32) -> bool;
    /// The state that a player places for `state` (`getStateForPlacement`).
    fn placement_state(&self, level: &mut dyn BlockLevel, pos: Pos, state: u32) -> u32;
    /// After a player placed the block at `pos` (`setPlacedBy`).
    fn placed_by(&self, level: &mut dyn BlockLevel, pos: Pos);
    /// After the block at `pos` was set in place of `old` (`onPlace`).
    fn placed(&self, level: &mut dyn BlockLevel, pos: Pos, old: u32);
    /// The block of `old` is gone from `pos` (`affectNeighborsAfterRemoval`).
    fn removed(&self, level: &mut dyn BlockLevel, pos: Pos, old: u32);
    /// A neighbour changed; `block` is the index of the block that changed.
    fn neighbour_changed(&self, level: &mut dyn BlockLevel, pos: Pos, block: u32);
    /// The state of the block at `pos` after its neighbour on `side` changed. Air breaks it.
    fn update_shape(&self, level: &mut dyn BlockLevel, pos: Pos, state: u32, side: Side) -> u32;
    /// The diagonal shape updates of a state (`updateIndirectNeighbourShapes`).
    fn indirect_shapes(&self, level: &mut dyn BlockLevel, pos: Pos, state: u32);
    /// The scheduled tick of the block at `pos` is due.
    fn tick(&self, level: &mut dyn BlockLevel, pos: Pos);
    /// A player who looks toward `yaw` uses the block. False if nothing happened.
    fn use_block(&self, level: &mut dyn BlockLevel, pos: Pos, yaw: f32) -> bool;
    /// Whether entities that touch a block of the state matter to it.
    fn touches(&self, state: u32) -> bool;
    /// Whether the block of the state conducts redstone power (`isRedstoneConductor`).
    fn conducts(&self, _state: u32) -> bool {
        false
    }
    /// An entity reaches into the block at `pos` (`entityInside`).
    fn entity_inside(&self, level: &mut dyn BlockLevel, pos: Pos);
    /// Shears are about to break the block at `pos`.
    fn sheared(&self, level: &mut dyn BlockLevel, pos: Pos);
    /// Whether a block of the state gives comparators a signal by itself.
    fn gives_output(&self, state: u32) -> bool;
    /// The signal that comparators read at `pos` may have changed
    /// (`updateNeighbourForOutputSignal`).
    fn output_changed(&self, level: &mut dyn BlockLevel, pos: Pos);
}
