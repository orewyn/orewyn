//! What the engine needs from the world around it.

use loam_world::BlockPos;

use crate::redstone::{BlockId, Direction, TorchToggles};

/// The order of scheduled ticks that are due in the same tick: the first variant runs first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TickPriority {
    /// Vanilla's `EXTREMELY_HIGH`.
    ExtremelyHigh,
    /// Vanilla's `VERY_HIGH`.
    VeryHigh,
    /// Vanilla's `HIGH`.
    High,
    /// Vanilla's `NORMAL`.
    Normal,
}

/// Which updates a block change sends, after the client learns of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flags {
    /// Vanilla flags 2: shape updates, no neighbour updates.
    Shapes,
    /// Vanilla flags 3: neighbour updates and shape updates.
    NeighborsAndShapes,
}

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

/// Which entities press a plate or a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entities {
    /// Every entity.
    All,
    /// Living entities only.
    Living,
    /// Arrows only.
    Arrows,
}

/// The world as the engine sees it. A host implements it with the block store, the neighbour
/// update queue of vanilla (depth first, with `max-chained-neighbor-updates`) and the scheduled
/// tick queue. The contract of each method is that of the vanilla method named with it.
pub trait Host {
    /// The block state at `pos` (`getBlockState`). Outside the loaded world, air.
    fn state(&self, pos: BlockPos) -> u32;
    /// `Level.setBlock`. Before it returns, the host runs the hooks of the old and new state
    /// ([`crate::redstone::Redstone::removed`], if the block changed and `flags` send neighbour updates,
    /// then [`crate::redstone::Redstone::placed`]), then, as `flags` say, the neighbour updates, the
    /// analog output updates and the shape updates.
    fn set_state(&mut self, pos: BlockPos, state: u32, flags: Flags);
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
    /// The output of the one item frame at `pos` that faces `facing`, if there is exactly one.
    fn frame_signal(&self, pos: BlockPos, facing: Direction) -> Option<u8>;
    /// The output that the comparator at `pos` stores in its block entity; 0 for a new one.
    fn comparator_output(&self, pos: BlockPos) -> u8;
    /// Stores the output of the comparator at `pos`.
    fn set_comparator_output(&mut self, pos: BlockPos, output: u8);
    /// The number of entities of a kind that touch the plate or button at `pos`.
    fn entity_count(&self, pos: BlockPos, kind: Entities) -> u32;
    /// Primes the TNT at `pos` (`TntBlock.prime`). False if TNT may not explode here.
    fn prime_tnt(&mut self, pos: BlockPos) -> bool;
}
