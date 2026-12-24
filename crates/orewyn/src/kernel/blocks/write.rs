//! The one path that changes blocks: players, plugins and neighbour updates all go through it.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{BlockView, Effect, Pos, Side};

use super::effects::Cue;
use super::neighbors::{NeighbourQueue, Update};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;

/// The changes of one tick in one world, waiting to be sent.
#[derive(Debug, Default)]
pub(crate) struct Changed {
    /// The latest state of each block.
    pub blocks: BTreeMap<Pos, u32>,
    /// What players hear and see of them.
    pub cues: Vec<Cue>,
    /// Blocks that broke and have not dropped their loot: where, and the state they had.
    pub broken: Vec<(Pos, u32)>,
}

/// Writes blocks of one world.
pub(crate) struct Editor<'a> {
    pub chunks: &'a mut WorldChunks,
    pub changed: &'a mut Changed,
}

impl Editor<'_> {
    /// Sets a block. With `updates`, its neighbours react as in vanilla. Returns false where
    /// the position is not in a loaded chunk.
    pub(crate) fn set(&mut self, pos: Pos, state: u32, updates: bool) -> bool {
        let mut queue = NeighbourQueue::default();
        if !self.change(pos, state, updates.then_some(&mut queue)) {
            return false;
        }
        let dropped = queue.run(|u, q| self.update(u, q));
        if dropped > 0 {
            tracing::error!(?pos, dropped, "a chain of neighbour updates was cut");
        }
        true
    }

    /// Tells the neighbours of a block that was set without updates, as vanilla does after
    /// `setblock` and `fill`.
    pub(crate) fn notify(&mut self, pos: Pos) {
        let mut queue = NeighbourQueue::default();
        queue.changed(pos);
        self.chunks.tick_after_update(pos);
        let dropped = queue.run(|u, q| self.update(u, q));
        if dropped > 0 {
            tracing::error!(?pos, dropped, "a chain of neighbour updates was cut");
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

    fn change(&mut self, pos: Pos, state: u32, queue: Option<&mut NeighbourQueue>) -> bool {
        let Some(old) = self.chunks.set_block(pos, state) else {
            return false;
        };
        if old == state {
            return true;
        }
        self.changed.blocks.insert(pos, state);
        let (mut queue, placed) = (queue, self.on_place(pos, state));
        // A block that the placed one turns into another tells its neighbours as itself.
        let replaced = placed.iter().any(|(at, _)| *at == pos);
        for (at, next) in placed {
            self.hear(at, next, None);
            self.change(at, next, queue.as_deref_mut());
        }
        if !replaced {
            if let Some(q) = queue {
                q.changed(pos);
            }
            self.chunks.tick_after_update(pos);
            // Vanilla's flags for these: no neighbour is told.
            for (at, portal) in crate::kernel::portals::light::lit(self.chunks, pos) {
                self.change(at, portal, None);
            }
        }
        true
    }

    /// What the block's provider sets right after a block was set.
    fn on_place(&self, pos: Pos, state: u32) -> Vec<(Pos, u32)> {
        let provider = self.chunks.behaviour(state);
        provider.map_or_else(Vec::new, |p| p.on_place(&*self.chunks, pos, state))
    }

    fn update(&mut self, update: Update, queue: &mut NeighbourQueue) {
        let (pos, next) = match update {
            Update::Neighbour { pos, source } => {
                let Some(state) = self.chunks.state(pos) else {
                    return;
                };
                let provider = self.chunks.behaviour(state);
                let next = provider.map_or_else(Vec::new, |b| {
                    b.neighbour_changed(&*self.chunks, pos, state, source)
                });
                for (at, next) in next {
                    self.hear(at, next, None);
                    self.change(at, next, Some(queue));
                }
                self.chunks.tick_after_update(pos);
                return;
            }
            Update::Shape { pos, side } => {
                let (Some(state), Some(other)) =
                    (self.chunks.state(pos), self.chunks.state(side.from(pos)))
                else {
                    return;
                };
                let next = self
                    .chunks
                    .behaviour(state)
                    .map(|b| b.update_shape(&*self.chunks, pos, state, side, other))
                    .filter(|n| *n != state);
                if next == Some(self.chunks.air()) {
                    self.broke(pos, state);
                    self.changed.broken.push((pos, state));
                }
                (pos, next.map(|n| self.left_behind(state, n)))
            }
        };
        if let Some(next) = next {
            self.change(pos, next, Some(queue));
        }
    }

    /// Notes what players hear of the block at `pos` when it turns into `next`.
    pub(crate) fn hear(&mut self, pos: Pos, next: u32, except: Option<EntityId>) {
        let effect = self.chunks.state(pos).and_then(|old| {
            let provider = self.chunks.behaviour(next)?;
            provider.change_effect(old, next)
        });
        if let Some(effect) = effect {
            // The client of who did it has played its own sounds, but not the rest.
            let except = except.filter(|_| matches!(effect, Effect::Sound(_)));
            self.changed.cues.push(Cue::new(pos, effect).except(except));
        }
    }

    /// The block of `state` at `pos` breaks because a neighbour changed.
    fn broke(&mut self, pos: Pos, state: u32) {
        let provider = self.chunks.behaviour(state);
        if let Some(effect) = provider.and_then(|p| p.break_effect(state)) {
            self.changed.cues.push(Cue::new(pos, effect));
        }
    }

    /// Whether the block of a state is or holds water.
    fn holds_water(&self, state: u32) -> bool {
        self.chunks
            .behaviour(state)
            .and_then(|b| b.fluid_of(state))
            .is_some_and(|fluid| fluid.ends_with("water"))
    }

    /// What is left when the block of `old` breaks into `new`: a block in water leaves water.
    pub(crate) fn left_behind(&self, old: u32, new: u32) -> u32 {
        let water = self.chunks.water();
        let air = self.chunks.air();
        let wet = self.holds_water(old);
        match water {
            Some(water) if new == air && wet && !self.chunks.is_water(old) => water,
            _ => new,
        }
    }
}
