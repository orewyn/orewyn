//! Vanilla's `CollectingNeighborUpdater`: updates run depth first, in the order they were
//! made, and a chain longer than the limit drops the rest.

use std::rc::Rc;

use orewyn::vanilla::redstone::{BlockId, Direction, Flags, offset};
use orewyn_shared::world::BlockPos;

use super::World;

/// `max-chained-neighbor-updates` of a default server.
const LIMIT: u32 = 1_000_000;

#[derive(Debug, Clone, Copy)]
pub(super) enum Update {
    Simple(BlockPos, BlockId),
    /// The six neighbours of a position, from the one at this index of the update order.
    Multi(BlockPos, BlockId, Option<Direction>, usize),
    Shape(BlockPos, Direction),
}

#[derive(Debug, Default)]
pub(super) struct Updater {
    stack: Vec<Update>,
    added: Vec<Update>,
    count: u32,
}

impl World {
    pub(super) fn add_simple(&mut self, pos: BlockPos, source: BlockId) {
        self.add(Update::Simple(pos, source));
    }

    pub(super) fn add_multi(&mut self, pos: BlockPos, source: BlockId, except: Option<Direction>) {
        self.add(Update::Multi(pos, source, except, 0));
    }

    pub(super) fn add_shape(&mut self, pos: BlockPos, dir: Direction) {
        self.add(Update::Shape(pos, dir));
    }

    fn add(&mut self, update: Update) {
        let running = self.updater.count > 0;
        let over = self.updater.count >= LIMIT;
        self.updater.count += 1;
        if !over {
            if running {
                self.updater.added.push(update);
            } else {
                self.updater.stack.push(update);
            }
        }
        if !running {
            self.run_updates();
        }
    }

    fn run_updates(&mut self) {
        while !self.updater.stack.is_empty() || !self.updater.added.is_empty() {
            while let Some(update) = self.updater.added.pop() {
                self.updater.stack.push(update);
            }
            while self.updater.added.is_empty() {
                let Some(update) = self.updater.stack.pop() else {
                    break;
                };
                let Some(rest) = self.run_one(update) else {
                    break;
                };
                self.updater.stack.push(rest);
            }
        }
        self.updater.count = 0;
    }

    /// Runs the next step of an update and returns what is left of it.
    fn run_one(&mut self, update: Update) -> Option<Update> {
        let engine = Rc::clone(&self.engine);
        match update {
            Update::Simple(pos, source) => engine.neighbor_changed(self, pos, source),
            Update::Multi(pos, source, except, from) => {
                let mut rest = Direction::UPDATE_ORDER
                    .iter()
                    .enumerate()
                    .skip(from)
                    .filter(|(_, d)| Some(**d) != except);
                let (index, dir) = rest.next()?;
                let more = rest.next().is_some();
                engine.neighbor_changed(self, offset(pos, *dir), source);
                return more.then_some(Update::Multi(pos, source, except, index + 1));
            }
            Update::Shape(pos, dir) => {
                let state = self.state_at(pos);
                let new = engine.update_shape(self, pos, state, dir);
                if new != state {
                    let flags = if new == 0 {
                        Flags::NeighborsAndShapes
                    } else {
                        Flags::Shapes
                    };
                    self.write(pos, new, flags);
                }
            }
        }
        None
    }
}
