//! What the engine needs from the world around it.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::{Flags, Moving, Pushing, TouchBox};
use orewyn_shared::world::ticks::TickPriority;

use crate::vanilla::redstone::{BlockId, Direction, TorchToggles};

/// How much of a face must be solid to hold a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// The whole face.
    Full,
    /// The rim of the face (vanilla `RIGID`).
    Rigid,
    /// The middle of the face (vanilla `CENTER`).
    Center,
}

/// Which entities press a plate, a button or a tripwire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entities {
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

/// What a block of this engine sounds like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noise {
    /// A note block: the index of its instrument, as [`Host::instrument`] names it, and its
    /// note.
    Note {
        /// Vanilla's ordinal of the instrument.
        instrument: u8,
        /// 0 to 24.
        note: u8,
    },
    /// A bell that rings.
    Bell,
    /// A shelf that gains or loses its signal.
    Shelf {
        /// Whether it is powered now.
        powered: bool,
    },
    /// A copper bulb that lights or goes out.
    Bulb {
        /// Whether it is lit now.
        lit: bool,
    },
    /// A big dripleaf that tilts further, or comes back up.
    Tilt {
        /// Whether it comes back up.
        up: bool,
    },
}

/// The world as the engine sees it. A host implements it with the block store, the neighbour
/// update queue of vanilla (depth first, with `max-chained-neighbor-updates`) and the scheduled
/// tick queue. The contract of each method is that of the vanilla method named with it.
pub trait Host {
    /// The block state at `pos` (`getBlockState`). Outside the loaded world, air.
    fn state(&self, pos: BlockPos) -> u32;
    /// `Level.setBlock`. Before it returns, the host runs the hooks of the old and new state
    /// ([`crate::vanilla::redstone::Redstone::removed`], if the block changed and `flags` send neighbour updates,
    /// then [`crate::vanilla::redstone::Redstone::placed`]), then, as `flags` say, the neighbour updates, the
    /// analog output updates and the shape updates.
    fn set_state(&mut self, pos: BlockPos, state: u32, flags: Flags);
    /// The dispenser or dropper at `pos` gives out an item (`dispenseFrom`). A host with no
    /// items does nothing.
    fn dispense(&mut self, _pos: BlockPos) {}
    /// The signal into the structure block at `pos` is `powered` now.
    fn structure_input(&mut self, _pos: BlockPos, _powered: bool) {}
    /// `Level.destroyBlock`: drops the items and removes the block, with flags 3.
    fn destroy(&mut self, pos: BlockPos);
    /// `updateNeighborsAt`: queues a notification of the six neighbours of `pos`, in
    /// [`Direction::UPDATE_ORDER`].
    fn update_neighbors(&mut self, pos: BlockPos, source: BlockId);
    /// `updateNeighborsAtExceptFromFacing`.
    fn update_neighbors_except(&mut self, pos: BlockPos, source: BlockId, except: Direction);
    /// `neighborChanged`: queues a notification of the block at `pos`.
    fn neighbor_changed(&mut self, pos: BlockPos, source: BlockId);
    /// `neighborShapeChanged`: queues a shape update of `pos`, whose neighbour in `dir` is at
    /// `neighbor_pos`.
    fn shape_update(&mut self, pos: BlockPos, dir: Direction, neighbor_pos: BlockPos);
    /// `scheduleTick` in `delay` game ticks. A second tick for a position and block that
    /// already wait is ignored.
    fn schedule_tick(&mut self, pos: BlockPos, block: BlockId, delay: u32, priority: TickPriority);
    /// Whether a tick for `pos` and `block` is due in this tick and has not run yet
    /// (`willTickThisTick`).
    fn will_tick_this_tick(&self, pos: BlockPos, block: BlockId) -> bool;
    /// Whether a tick for the block at `pos` waits (`hasScheduledTick`).
    fn has_scheduled_tick(&self, pos: BlockPos, block: BlockId) -> bool;
    /// The game time in ticks.
    fn game_time(&self) -> u64;
    /// The redstone torch history of this world or region; see [`TorchToggles`].
    fn torch_toggles(&mut self) -> &mut TorchToggles;
    /// Whether the block carries power through itself (`isRedstoneConductor`). `state` is the
    /// state at `pos`, so that the host does not read it again.
    fn is_conductor(&self, pos: BlockPos, state: u32) -> bool;
    /// Whether `face` of the block at `pos` can hold a block (`isFaceSturdy`).
    fn is_face_sturdy(&self, pos: BlockPos, face: Direction, support: Support) -> bool;
    /// The analog output of the block at `pos` seen from `face`, or `None` for a block with
    /// none (`hasAnalogOutputSignal`, `getAnalogOutputSignal`).
    fn container_signal(&self, pos: BlockPos, face: Direction) -> Option<u8>;
    /// Tells the comparators that read the block at `pos` that its signal may have changed
    /// (`updateNeighbourForOutputSignal`).
    fn output_changed(&mut self, _pos: BlockPos) {}
    /// The output of the one item frame at `pos` that faces `facing`, if there is exactly one.
    fn frame_signal(&self, pos: BlockPos, facing: Direction) -> Option<u8>;
    /// The output that the comparator at `pos` stores in its block entity; 0 for a new one.
    fn comparator_output(&self, pos: BlockPos) -> u8;
    /// Stores the output of the comparator at `pos`.
    fn set_comparator_output(&mut self, pos: BlockPos, output: u8);
    /// The number of entities of a kind that touch `area` of the block at `pos`.
    fn entity_count(&self, pos: BlockPos, area: TouchBox, kind: Entities) -> u32;
    /// How a piston meets `state` (`getPistonPushReaction`, `getDestroySpeed`,
    /// `hasBlockEntity`).
    fn pushing(&self, state: u32) -> Pushing;
    /// Whether `pos` is inside the world border.
    fn within_border(&self, pos: BlockPos) -> bool;
    /// Whether the block at `pos` is there to be read and written: its chunk is loaded.
    fn loaded(&self, pos: BlockPos) -> bool;
    /// `state` without the water that it holds.
    fn dried(&self, state: u32) -> u32;
    /// The lowest and highest block layer of the world.
    fn height(&self) -> (i32, i32);
    /// `updateFromNeighbourShapes`: `state` as it would be at `pos`; air means it cannot stay.
    fn shaped(&mut self, pos: BlockPos, state: u32) -> u32;
    /// `dropResources`: drops the items of `state` at `pos`, without removing the block.
    fn drop_resources(&mut self, pos: BlockPos, state: u32);
    /// `blockEvent`: queues an event of the block at `pos`, which
    /// [`crate::vanilla::redstone::Redstone::block_event`] runs after the scheduled ticks.
    fn block_event(&mut self, pos: BlockPos, block: BlockId, id: u8, param: u8);
    /// Whether the level runs its tick (`isHandlingTick`).
    fn in_tick(&self) -> bool;
    /// The moving block entity at `pos`.
    fn moving(&self, pos: BlockPos) -> Option<Moving>;
    /// `setBlockEntity` of a moving block, which replaces the one that is there.
    fn set_moving(&mut self, pos: BlockPos, moving: Moving);
    /// `removeBlockEntity` of a moving block.
    fn remove_moving(&mut self, pos: BlockPos);
    /// Moves the entities that the moving block meets on its way to `progress`.
    fn push_entities(&mut self, pos: BlockPos, moving: &Moving, progress: f32);
    /// The sound of a piston that extends or contracts.
    fn piston_sound(&mut self, pos: BlockPos, extends: bool);
    /// Plays the sound of the block at `pos` to those near it.
    fn noise(&mut self, pos: BlockPos, noise: Noise);
    /// The instrument that a note block takes from `state` (`BlockState.instrument`), as
    /// vanilla's ordinal of it.
    fn instrument(&self, state: u32) -> u8;
    /// The number of players who have the container at `pos` open.
    fn openers(&self, pos: BlockPos) -> u32;

    /// The sky light at `pos` less the darkening of the hour and the weather
    /// (`getEffectiveSkyBrightness`), and the angle of the sun in degrees.
    fn daylight(&self, pos: BlockPos) -> (i32, f32);
    /// Whether the jukebox at `pos` plays a song.
    fn playing(&self, pos: BlockPos) -> bool;
    /// Whether the test block at `pos` gives its own signal, as a start block that
    /// triggered.
    fn test_powered(&self, _pos: BlockPos) -> bool {
        false
    }
    /// The signal into the test block at `pos` is `powered` now.
    fn test_input(&mut self, _pos: BlockPos, _powered: bool) {}
    /// Primes the TNT at `pos` (`TntBlock.prime`). False if TNT may not explode here.
    fn prime_tnt(&mut self, pos: BlockPos) -> bool;
}
