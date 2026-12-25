//! Behaviour that changes the world from inside a hook, as redstone does: one block change
//! runs the hooks of others before it returns. A provider whose blocks work this way returns
//! [`LiveBlocks`] from [`super::BlockBehaviour::live`]; the kernel is the [`BlockLevel`] that
//! its hooks act on.

use crate::world::behaviour::{BlockView, Effect, Pos, Side};
use crate::world::ticks::TickPriority;

mod piston;
mod toggles;

pub use piston::{Flags, Moving, Pistons, PushReaction, Pushing};

pub use toggles::TorchToggles;

/// A box in a block, from its lowest corner, that an entity presses when it reaches into it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchBox {
    /// The corner of the smallest coordinates.
    pub min: [f64; 3],
    /// The corner of the largest coordinates.
    pub max: [f64; 3],
}

/// Where a minecart presses a detector rail (`getSearchBB`).
pub const DETECTOR: TouchBox = TouchBox {
    min: [0.2, 0.0, 0.2],
    max: [0.8, 0.8, 0.8],
};

/// Which entities press a plate, a button, a tripwire or a big dripleaf.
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
    /// Entities on the ground, with their feet above the bottom of the area.
    Standing,
}

/// Where a player clicks a live block.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    /// Where the player looks, in degrees.
    pub yaw: f32,
    /// The clicked side.
    pub face: Side,
    /// How high in the block the click was, from 0 to 1.
    pub height: f32,
    /// Whether the player holds a mob head, which some blocks take on top of them.
    pub head: bool,
}

impl Click {
    /// A click on the north side, in the middle, by a player who looks along `yaw`.
    #[must_use]
    pub const fn looking(yaw: f32) -> Self {
        Self {
            yaw,
            face: Side::North,
            height: 0.5,
            head: false,
        }
    }
}

/// The world as a live block sees it (vanilla's `Level`). Changes apply before the call
/// returns; the updates they cause run depth first, in the order they were made.
pub trait BlockLevel: BlockView {
    /// Sets a block with vanilla's `setBlock` flags.
    fn set(&mut self, pos: Pos, state: u32, flags: Flags);
    /// Vanilla's `updateFromNeighbourShapes`: `state` as it would be at `pos`.
    fn shaped(&mut self, pos: Pos, state: u32) -> u32;
    /// `state` without the water that it holds.
    fn dried(&self, state: u32) -> u32;
    /// Whether vanilla's build limits hold `pos`.
    fn height(&self) -> (i32, i32);
    /// Queues a block event (`blockEvent`), which runs after the scheduled ticks of the tick
    /// and reaches the clients when [`LiveBlocks::block_event`] says so.
    fn block_event(&mut self, pos: Pos, block: u32, id: u8, param: u8);
    /// Queues the dispenser or dropper at `pos`, which gives out an item after the scheduled
    /// ticks of the tick.
    fn dispense(&mut self, pos: Pos);
    /// Whether the tick of the level runs (`isHandlingTick`).
    fn in_tick(&self) -> bool;
    /// The moving block at `pos`, if there is one.
    fn moving(&self, pos: Pos) -> Option<Moving>;
    /// Sets or replaces the moving block at `pos`.
    fn set_moving(&mut self, pos: Pos, moving: Moving);
    /// Removes the moving block at `pos`.
    fn remove_moving(&mut self, pos: Pos);
    /// Pushes the entities that the moving block at `pos` meets on its way to `progress`.
    fn push_entities(&mut self, pos: Pos, moving: &Moving, progress: f32);
    /// Plays an effect of the block at `pos` to those near it.
    fn play(&mut self, pos: Pos, effect: Effect);
    /// Drops the items of `state` at `pos`, without removing the block.
    fn drop_resources(&mut self, pos: Pos, state: u32);
    /// Breaks the block, which leaves air and tells the neighbours.
    fn destroy(&mut self, pos: Pos);
    /// Tells the neighbours of `pos` but `except` that the block of index `block` changed
    /// (`updateNeighborsAt`).
    fn update_neighbours(&mut self, pos: Pos, block: u32, except: Option<Side>);
    /// Tells the block at `pos` alone (`neighborChanged`).
    fn notify(&mut self, pos: Pos, block: u32);
    /// Queues a shape update of `pos` from its neighbour on `side`.
    fn shape_update(&mut self, pos: Pos, side: Side);
    /// Schedules a tick at `pos`, `delay` ticks from now, for the block with index `block` in
    /// the block registry; a second one for it is ignored.
    fn schedule_tick(&mut self, pos: Pos, block: u32, delay: u32, priority: TickPriority);
    /// Whether a tick for the block at `pos` is due in this tick and has not run yet.
    fn will_tick(&self, pos: Pos) -> bool;
    /// Whether a tick for the block `block` at `pos` waits.
    fn has_tick(&self, pos: Pos, block: u32) -> bool;
    /// The game time in ticks.
    fn game_time(&self) -> u64;
    /// The recent redstone torch toggles of this world.
    fn torch_toggles(&mut self) -> &mut TorchToggles;
    /// The signal of the contents of the container at `pos`, or `None` if it is none.
    fn container_signal(&self, pos: Pos) -> Option<u8>;
    /// The number of players who have the container at `pos` open.
    fn openers(&self, pos: Pos) -> u32;
    /// Whether the jukebox at `pos` plays a song.
    fn playing(&self, pos: Pos) -> bool;
    /// The number of entities of a kind that touch `area` of the block at `pos`.
    fn entities_on(&self, pos: Pos, area: TouchBox, kind: Pressing) -> u32;
    /// Whether the test block at `pos` gives its own signal.
    fn test_powered(&self, _pos: Pos) -> bool {
        false
    }
    /// The signal into the structure block at `pos` is `powered` now.
    fn structure_input(&mut self, _pos: Pos, _powered: bool) {}
    /// The signal into the test block at `pos` is `powered` now.
    fn test_input(&mut self, _pos: Pos, _powered: bool) {}
    /// The output that the comparator at `pos` stores; 0 for a new one.
    fn comparator_output(&self, pos: Pos) -> u8;
    /// Spawns primed TNT for the TNT at `pos`, which the caller then removes. False, with
    /// nothing done, where TNT may not explode.
    fn prime_tnt(&mut self, _pos: Pos) -> bool {
        false
    }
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
    /// `moved` is true where a piston took it.
    fn removed(&self, level: &mut dyn BlockLevel, pos: Pos, old: u32, moved: bool);
    /// A neighbour changed; `block` is the index of the block that changed.
    fn neighbour_changed(&self, level: &mut dyn BlockLevel, pos: Pos, block: u32);
    /// The state of the block at `pos` after its neighbour on `side` changed. Air breaks it.
    fn update_shape(&self, level: &mut dyn BlockLevel, pos: Pos, state: u32, side: Side) -> u32;
    /// The diagonal shape updates of a state (`updateIndirectNeighbourShapes`).
    fn indirect_shapes(&self, level: &mut dyn BlockLevel, pos: Pos, state: u32);
    /// The scheduled tick of the block at `pos` is due.
    fn tick(&self, level: &mut dyn BlockLevel, pos: Pos);
    /// A player uses the block. False if nothing happened.
    fn use_block(&self, level: &mut dyn BlockLevel, pos: Pos, click: Click) -> bool;
    /// Lightning struck the block at `pos` (`onLightningStrike`).
    fn lightning(&self, _level: &mut dyn BlockLevel, _pos: Pos) {}
    /// The book on the lectern at `pos` was turned to another page (`signalPageChange`).
    fn page_turned(&self, _level: &mut dyn BlockLevel, _pos: Pos) {}
    /// A gust of wind reaches the block (`onExplosionHit` of a block that it triggers).
    fn blown(&self, _level: &mut dyn BlockLevel, _pos: Pos) {}
    /// A player hits the block, as at the start of breaking it (`attack`).
    fn attack(&self, level: &mut dyn BlockLevel, pos: Pos);
    /// The number of players who have the container at `pos` open changed.
    fn openers_changed(&self, level: &mut dyn BlockLevel, pos: Pos);
    /// Whether entities that touch a block of the state matter to it.
    fn touches(&self, state: u32) -> bool;
    /// Whether the block of the state conducts redstone power (`isRedstoneConductor`).
    fn conducts(&self, _state: u32) -> bool {
        false
    }
    /// An entity reaches into the block at `pos` (`entityInside`).
    fn entity_inside(&self, level: &mut dyn BlockLevel, pos: Pos);
    /// An entity that does not sneak is on the block at `pos` (`stepOn`).
    fn step_on(&self, _level: &mut dyn BlockLevel, _pos: Pos) {}
    /// A projectile hit the block at `pos` at `point` (`onProjectileHit`), an arrow or a
    /// trident if `arrow`. Returns whether it was a target.
    fn projectile_hit(
        &self,
        _level: &mut dyn BlockLevel,
        _pos: Pos,
        _point: [f64; 3],
        _arrow: bool,
    ) -> bool {
        false
    }
    /// A player is about to break the block at `pos` (`playerWillDestroy`), with shears or
    /// not, and with drops or, in creative mode, without.
    fn will_destroy(&self, level: &mut dyn BlockLevel, pos: Pos, shears: bool, drops: bool);
    /// Whether a block of the state gives comparators a signal by itself.
    fn gives_output(&self, state: u32) -> bool;
    /// A queued block event of the block at `pos`. If the clients are to play it too, the
    /// ID of its block in the block registry.
    fn block_event(&self, level: &mut dyn BlockLevel, pos: Pos, id: u8, param: u8) -> Option<u32>;
    /// How far the piston at `pos` reaches with its block event `id`; `None` for no piston.
    fn piston_reach(&self, _level: &mut dyn BlockLevel, _pos: Pos, _id: u8) -> Option<Pos> {
        None
    }
    /// The tick of the moving block at `pos`.
    fn tick_moving(&self, level: &mut dyn BlockLevel, pos: Pos);
    /// The signal that comparators read at `pos` may have changed
    /// (`updateNeighbourForOutputSignal`).
    fn output_changed(&self, level: &mut dyn BlockLevel, pos: Pos);
}
