//! The one path that changes blocks: players, plugins and neighbour updates all go through it.

use orewyn_shared::world::ticks::Released;
use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{BlockLevel, BlockView, Flags, Pos, Side};

use super::effects::Cue;
use super::neighbors::{NeighbourQueue, Update, neighbours, shapes};
use super::pistons::Push;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::explosion::Blast;
use crate::kernel::store::EntityId;
use crate::plugin::BlockHook;

/// The changes of one tick in one world, waiting to be sent.
#[derive(Debug, Default)]
pub(crate) struct Changed {
    /// The latest state of each block.
    pub blocks: BTreeMap<Pos, u32>,
    /// What changed before the first block event of the tick, which clients must have before
    /// they play it.
    pub before_events: BTreeMap<Pos, u32>,
    /// Block events that clients play themselves, ahead of the changes that follow.
    pub events: Vec<Cue>,
    /// What players hear and see of them.
    pub cues: Vec<Cue>,
    /// Blocks that broke and have not dropped their loot: where, and the state they had.
    pub broken: Vec<(Pos, u32)>,
    /// Mobs that blocks let appear and that are not there yet.
    pub spawns: Vec<(&'static str, [f64; 3], f32)>,
    /// Mobs that left a bucket and are not there yet.
    pub releases: Vec<Released>,
    /// Moving blocks that moved on, for the entities in their way.
    pub pushes: Vec<Push>,
    /// Explosions that are due.
    pub blasts: Vec<Blast>,
    /// The minecarts whose fuse was lit, by number.
    pub primed: Vec<u64>,
    /// The minecarts that fire broke, by number.
    pub wrecked: Vec<u64>,
}

/// Writes blocks of one world.
pub(crate) struct Editor<'a> {
    pub chunks: &'a mut WorldChunks,
    pub changed: &'a mut Changed,
    /// The player whose use changes blocks, who has heard of it already.
    pub actor: Option<EntityId>,
    queue: NeighbourQueue,
}

impl<'a> Editor<'a> {
    pub(crate) fn new(chunks: &'a mut WorldChunks, changed: &'a mut Changed) -> Self {
        Self {
            chunks,
            changed,
            actor: None,
            queue: NeighbourQueue::default(),
        }
    }

    /// Sets a block; with `updates` neighbours react. False where no chunk is loaded.
    pub(crate) fn set(&mut self, pos: Pos, state: u32, updates: bool) -> bool {
        let flags = if updates { Flags::ALL } else { Flags::QUIET };
        self.change(pos, state, flags)
    }

    /// Tells the neighbours of a block that was set without updates, as vanilla does after
    /// `setblock` and `fill`.
    pub(crate) fn notify(&mut self, pos: Pos) {
        self.chunks.tick_after_update(pos);
        let block = self
            .chunks
            .state(pos)
            .map_or(0, |s| self.chunks.block_of(s));
        self.queue_all(neighbours(pos, block).chain(shapes(pos)));
    }

    /// Queues updates and, unless a chain runs already, runs them.
    pub(crate) fn queue_all(&mut self, updates: impl IntoIterator<Item = Update>) {
        updates.into_iter().for_each(|u| self.queue.push(u));
        if !self.queue.start() {
            return;
        }
        while let Some(next) = self.queue.take() {
            self.update(next);
        }
        let dropped = self.queue.finish();
        if dropped > 0 {
            tracing::error!(
                minecraft.operation.dropped = dropped,
                "a chain of neighbour updates was cut"
            );
        }
    }

    /// Tells the blocks around `pos`, which holds `state`, that it changed.
    pub(crate) fn tell_neighbours(&mut self, pos: Pos, state: u32) {
        let registry = self.chunks.registry();
        if let Some(block) = registry.and_then(|r| r.state(state)).map(|s| s.block) {
            BlockLevel::update_neighbours(self, pos, block, None);
        }
    }

    /// The state that `state` turns into at `pos` when it sees the blocks around it. A state
    /// that would turn into air stays.
    pub(crate) fn shaped(&self, pos: Pos, state: u32) -> u32 {
        let shaped = Side::SHAPE_ORDER.iter().fold(state, |state, side| {
            let (Some(provider), Some(other)) = (
                self.chunks.behaviour(state),
                self.chunks.state(side.from(pos)),
            ) else {
                return state;
            };
            provider.update_shape(&*self.chunks, pos, state, *side, other)
        });
        if shaped == self.chunks.air() {
            state
        } else {
            shaped
        }
    }

    /// Vanilla's `updateFromNeighbourShapes`, which, unlike [`Self::shaped`], may give air.
    pub(crate) fn shaped_or_air(&mut self, pos: Pos, mut state: u32) -> u32 {
        for side in Side::SHAPE_ORDER {
            let air = self.chunks.air();
            let (false, Some(other)) = (state == air, self.chunks.state(side.from(pos))) else {
                break;
            };
            let Some(provider) = self.chunks.behaviour(state).cloned() else {
                break;
            };
            let mut next = provider.update_shape(&*self.chunks, pos, state, side, other);
            if let Some(live) = provider.live().filter(|l| l.acts(state) && next != air) {
                next = live.update_shape(self, pos, next, side);
            }
            state = next;
        }
        state
    }

    /// Vanilla's `setBlock`, with the hooks of the old and the new block.
    pub(crate) fn change(&mut self, pos: Pos, state: u32, flags: Flags) -> bool {
        let Some(old) = self.chunks.set_block(pos, state) else {
            return false;
        };
        if old == state {
            return true;
        }
        // A change that clients are not told of updates one that they are still to hear of.
        if flags.has(Flags::SHAPES) || self.changed.blocks.contains_key(&pos) {
            self.changed.blocks.insert(pos, state);
        }
        let block = self.chunks.block_of(state);
        let replaced_block = self.chunks.block_of(old) != block;
        if replaced_block {
            self.chunks.live.test_blocks.remove(&pos);
            self.chunks.forget_moving(pos);
            let moved = flags.has(Flags::MOVED);
            let claimed = &mut self.chunks.ticks.claimed;
            let was = Some(u64::from(old));
            if !claimed.note(old, BlockHook::Removing, pos, was)
                && (moved || flags.has(Flags::NEIGHBORS))
            {
                self.live(old, |live, level| live.removed(level, pos, old, moved));
            }
        }
        // A hook that changed the block again has done the rest; a strict load runs none.
        if flags.has(Flags::SKIP_ON_PLACE)
            || self.chunks.state(pos).map(|s| self.chunks.block_of(s)) != Some(block)
        {
            return true;
        }
        let claimed = &mut self.chunks.ticks.claimed;
        if claimed.note(state, BlockHook::Placing, pos, Some(u64::from(old))) {
            self.spread(pos, old, state, flags);
            return true;
        }
        let placed = self.on_place(pos, state);
        // A block that the placed one turns into another tells its neighbours as itself.
        let mut replaced = false;
        for (at, next) in placed {
            if !self.holds_back(at, next) {
                replaced |= at == pos;
                self.hear(at, next, None);
                self.change(at, next, flags);
            }
        }
        if replaced {
            return true;
        }
        self.live(state, |live, level| live.placed(level, pos, old));
        if self.chunks.state(pos) != Some(state) {
            return true;
        }
        self.chunks.tick_after_update(pos);
        self.spread(pos, old, state, flags);
        // Vanilla's flags for these: no neighbour is told.
        for (at, portal) in crate::kernel::portals::light::lit(self.chunks, pos) {
            self.change(at, portal, Flags::QUIET);
        }
        true
    }

    /// The updates that the change from `old` to `state` at `pos` sends.
    fn spread(&mut self, pos: Pos, old: u32, state: u32, flags: Flags) {
        if flags.has(Flags::NEIGHBORS) {
            let block = self.chunks.block_of(old);
            self.queue_all(neighbours(pos, block));
            self.output_changed(pos, old, state);
        }
        if flags.has(Flags::KNOWN_SHAPE) {
            return;
        }
        self.live(old, |live, level| live.indirect_shapes(level, pos, old));
        self.queue_all(shapes(pos));
        self.live(state, |live, level| live.indirect_shapes(level, pos, state));
    }

    /// Tells comparators of a new state with a signal or of a container, and, as vanilla's
    /// containers do, of one that is gone.
    fn output_changed(&mut self, pos: Pos, old: u32, state: u32) {
        let gone = self.chunks.holds_items(old)
            && self.chunks.block_of(old) != self.chunks.block_of(state);
        let holds = self.chunks.holds_items(state);
        self.live_any(state, |live, level| {
            if gone || holds || live.gives_output(state) {
                live.output_changed(level, pos);
            }
        });
    }

    /// What the block's provider sets right after a block was set.
    fn on_place(&self, pos: Pos, state: u32) -> Vec<(Pos, u32)> {
        let provider = self.chunks.behaviour(state);
        provider.map_or_else(Vec::new, |p| p.on_place(&*self.chunks, pos, state))
    }

    /// Notes what players hear of the block at `pos` when it turns into `next`.
    pub(crate) fn hear(&mut self, pos: Pos, next: u32, except: Option<EntityId>) {
        let effect = self.chunks.state(pos).and_then(|old| {
            let provider = self.chunks.behaviour(next)?;
            provider.change_effect(old, next)
        });
        if let Some(effect) = effect {
            self.changed.cues.push(Cue::new(pos, effect).by(except));
        }
    }

    /// The block of `state` at `pos` breaks because a neighbour changed.
    pub(super) fn broke(&mut self, pos: Pos, state: u32) {
        let provider = self.chunks.behaviour(state);
        if let Some(effect) = provider.and_then(|p| p.break_effect(state)) {
            self.changed.cues.push(Cue::new(pos, effect));
        }
    }
}
