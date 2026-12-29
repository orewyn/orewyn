//! Block events and moving blocks: what pistons keep in a world. A moving block is a block
//! entity of its chunk, saved as vanilla saves it.

mod geometry;
mod met;
mod nbt;
mod push;

use orewyn_contracts::BlockHook;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Effect, Moving, Pos};
use orewyn_shared::world::tag::Compound;
use orewyn_shared::world::ticks::Cause;

use super::effects::Cue;
use super::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::events::wire::BlockChange;

/// A queued block event: where, the block that queued it, its number and its parameter.
type Event = (Pos, u32, u8, u8);

/// A moving block that goes on to `progress`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Push {
    pub pos: Pos,
    /// As it was before the step.
    pub moving: Moving,
    pub progress: f32,
}

#[derive(Debug, Default)]
pub(crate) struct PistonState {
    events: VecDeque<Event>,
    /// Events that the plugins let through, with the reach that they saw.
    approved: BTreeMap<Event, Pos>,
    moving: BTreeMap<Pos, Moving>,
    /// The order in which moving blocks were added, which is the order of their ticks.
    order: Vec<Pos>,
    /// Whether the blocks of the world tick now.
    pub(crate) in_tick: bool,
}

impl PistonState {
    /// Vanilla keeps one of two equal events.
    pub(crate) fn queue(&mut self, event: Event) {
        if !self.events.contains(&event) {
            self.events.push_back(event);
        }
    }

    /// Queues an event again that the plugins did not cancel.
    pub(crate) fn approve(&mut self, event: Event, reach: Pos) {
        self.approved.insert(event, reach);
        self.queue(event);
    }

    fn keep(&mut self, pos: Pos, moving: Moving) {
        if self.moving.insert(pos, moving).is_none() {
            self.order.push(pos);
        }
    }

    fn drop_at(&mut self, pos: Pos) -> bool {
        let found = self.moving.remove(&pos).is_some();
        if found {
            self.order.retain(|p| *p != pos);
        }
        found
    }
}

impl WorldChunks {
    pub(crate) fn moving(&self, pos: Pos) -> Option<Moving> {
        self.live.pistons.moving.get(&pos).copied()
    }

    /// Keeps the block entity that travels with the moving block that is there.
    pub(crate) fn set_moving(&mut self, pos: Pos, moving: Moving) {
        let carried = self.carried(pos);
        self.set_moving_with(pos, moving, carried);
    }

    pub(crate) fn set_moving_with(&mut self, pos: Pos, moving: Moving, carried: Option<Compound>) {
        if let Some(registry) = self.registry_arc() {
            self.set_block_entity(pos, nbt::encode(&registry, &moving, carried));
        }
        self.live.pistons.keep(pos, moving);
    }

    /// The block entity that travels with the moving block at `pos`.
    pub(crate) fn carried(&self, pos: Pos) -> Option<Compound> {
        nbt::carried(self.block_entity(pos)?)
    }

    pub(crate) fn remove_moving(&mut self, pos: Pos) {
        if self.live.pistons.drop_at(pos) {
            self.remove_block_entity(pos);
        }
    }

    /// Forgets the moving block of a place whose block changed, which took its block entity.
    pub(crate) fn forget_moving(&mut self, pos: Pos) {
        self.live.pistons.drop_at(pos);
    }

    /// Takes up the moving blocks that a chunk that reached `full` was saved with.
    pub(crate) fn open_moving(&mut self, pos: ChunkPos) {
        let (Some(chunk), Some(registry)) = (self.full(pos), self.registry_arc()) else {
            return;
        };
        for (at, entity) in &chunk.block_entities {
            if let Some(moving) = nbt::decode(&registry, &entity.nbt) {
                self.live.pistons.keep([at.x, at.y, at.z], moving);
            }
        }
    }

    /// Drops the moving blocks of a chunk that left memory.
    pub(crate) fn close_moving(&mut self, chunk: ChunkPos) {
        let gone: Vec<Pos> = self
            .live
            .pistons
            .order
            .iter()
            .copied()
            .filter(|p| ChunkPos::of_block(p[0], p[2]) == chunk)
            .collect();
        for pos in gone {
            self.live.pistons.drop_at(pos);
        }
    }
}

impl Editor<'_> {
    /// Runs the block events, for the chunks that tick. The others keep theirs.
    pub(crate) fn run_block_events(&mut self, active: &BTreeSet<ChunkPos>) {
        let mut later = VecDeque::new();
        // The plugin whose events were noted and have not run.
        let mut waiting = None;
        while let Some(event) = self.chunks.live.pistons.events.pop_front() {
            let (pos, queued, id, param) = event;
            if !active.contains(&ChunkPos::of_block(pos[0], pos[2])) {
                later.push_back(event);
                continue;
            }
            let owner = self.chunks.state(pos).and_then(|state| {
                let claimed = &self.chunks.ticks.claimed;
                claimed.owner(state, BlockHook::BlockEvent)
            });
            // What follows the events of a plugin runs after them: the next call.
            if waiting.is_some() && waiting != owner {
                later.push_back(event);
                break;
            }
            // An approval is good for this one try, whatever comes of it.
            let approved = self.chunks.live.pistons.approved.remove(&event);
            let Some(state) = self.chunks.state(pos) else {
                continue;
            };
            if self.chunks.block_of(state) != queued {
                continue;
            }
            let data = Some(u64::from(id) | u64::from(param) << 8);
            let claimed = &mut self.chunks.ticks.claimed;
            if claimed.note(state, BlockHook::BlockEvent, pos, data) {
                waiting = owner;
                continue;
            }
            if self.holds_piston(event, state, approved) {
                continue;
            }
            self.changed.before_event();
            let mut played = None;
            self.live(state, |live, level| {
                played = live.block_event(level, pos, id, param);
            });
            if let Some(block) = played {
                let effect = Effect::Block {
                    action: id,
                    param,
                    block,
                };
                self.changed.events.push(Cue::new(pos, effect));
            }
        }
        later.append(&mut self.chunks.live.pistons.events);
        self.chunks.live.pistons.events = later;
    }

    /// Holds the move of a piston back while a plugin watches `orewyn:block/piston` and has
    /// not let a move with this reach through.
    fn holds_piston(&mut self, event: Event, state: u32, approved: Option<Pos>) -> bool {
        let (pos, _, id, param) = event;
        if !self
            .chunks
            .live
            .held
            .watched
            .watches(Cause::Piston(id, param))
        {
            return false;
        }
        let mut reach = None;
        self.live(state, |live, level| {
            reach = live.piston_reach(level, pos, id);
        });
        let Some(to) = reach.filter(|to| approved != Some(*to)) else {
            return false;
        };
        self.chunks.live.held.changes.push(BlockChange {
            from: pos,
            blocks: vec![(to, state)],
            was: state,
            cause: Cause::Piston(id, param),
            owner: None,
        });
        true
    }

    /// The ticks of the moving blocks, which run after those of the entities.
    pub(crate) fn tick_moving(&mut self, active: &BTreeSet<ChunkPos>) {
        for pos in self.chunks.live.pistons.order.clone() {
            if !active.contains(&ChunkPos::of_block(pos[0], pos[2])) {
                continue;
            }
            let Some(state) = self.chunks.state(pos) else {
                continue;
            };
            let claimed = &mut self.chunks.ticks.claimed;
            if !claimed.note(state, BlockHook::MovingTick, pos, None) {
                self.live(state, |live, level| live.tick_moving(level, pos));
            }
        }
    }
}
