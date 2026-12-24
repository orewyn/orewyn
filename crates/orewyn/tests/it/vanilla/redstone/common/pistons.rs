//! The block events and moving blocks of the in-memory host.

use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use orewyn::vanilla::redstone::{BlockId, Moving};
use orewyn_shared::world::BlockPos;

use super::World;

/// A queued block event: where, which block queued it, its number and its parameter.
type Event = (BlockPos, BlockId, u8, u8);

#[derive(Debug, Default)]
pub(super) struct Pistons {
    events: VecDeque<Event>,
    blocks: BTreeMap<BlockPos, Moving>,
    /// The order in which the moving blocks were added, which is the order of their ticks.
    order: Vec<BlockPos>,
    pub(super) in_tick: bool,
}

impl Pistons {
    /// Vanilla keeps one of two equal events.
    pub(super) fn queue(&mut self, event: Event) {
        if !self.events.contains(&event) {
            self.events.push_back(event);
        }
    }

    pub(super) fn get(&self, pos: BlockPos) -> Option<Moving> {
        self.blocks.get(&pos).copied()
    }

    pub(super) fn set(&mut self, pos: BlockPos, moving: Moving) {
        if self.blocks.insert(pos, moving).is_none() {
            self.order.push(pos);
        }
    }

    pub(super) fn remove(&mut self, pos: BlockPos) {
        if self.blocks.remove(&pos).is_some() {
            self.order.retain(|p| *p != pos);
        }
    }
}

impl World {
    pub(super) fn run_block_events(&mut self) {
        let engine = Rc::clone(&self.engine);
        while let Some((pos, block, id, param)) = self.pistons.events.pop_front() {
            engine.block_event(self, pos, block, id, param);
        }
    }

    pub(super) fn tick_moving(&mut self) {
        let engine = Rc::clone(&self.engine);
        for pos in self.pistons.order.clone() {
            engine.tick_moving(self, pos);
        }
    }
}
