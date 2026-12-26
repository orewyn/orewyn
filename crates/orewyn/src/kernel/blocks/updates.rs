//! What one queued update does.

use orewyn_shared::world::behaviour::{BlockView, Flags, Pos, Side};

use super::neighbors::Update;
use super::write::Editor;
use crate::plugin::BlockHook;

impl Editor<'_> {
    pub(super) fn update(&mut self, update: Update) {
        match update {
            Update::Neighbour { pos, source, block } => {
                let Some(state) = self.chunks.state(pos) else {
                    return;
                };
                let claimed = &mut self.chunks.ticks.claimed;
                if claimed.note(state, BlockHook::NeighbourChange, pos, None) {
                    return;
                }
                let provider = self.chunks.behaviour(state);
                let next = provider.map_or_else(Vec::new, |b| {
                    b.neighbour_changed(&*self.chunks, pos, state, source)
                });
                for (at, next) in next {
                    if self.holds_back(at, next) {
                        continue;
                    }
                    self.hear(at, next, None);
                    self.change(at, next, Flags::ALL);
                }
                self.chunks.tick_after_update(pos);
                if let Some(state) = self.chunks.state(pos) {
                    self.live(state, |live, level| {
                        live.neighbour_changed(level, pos, block);
                    });
                }
            }
            Update::Shape { pos, side } => self.shape(pos, side),
        }
    }

    fn shape(&mut self, pos: Pos, side: Side) {
        let (Some(state), Some(other)) =
            (self.chunks.state(pos), self.chunks.state(side.from(pos)))
        else {
            return;
        };
        let claimed = &mut self.chunks.ticks.claimed;
        if claimed.note(state, BlockHook::Shape, pos, None) {
            return;
        }
        let Some(provider) = self.chunks.behaviour(state).cloned() else {
            return;
        };
        let mut next = provider.update_shape(&*self.chunks, pos, state, side, other);
        let air = self.chunks.air();
        let live = provider.live().filter(|l| l.acts(state));
        if let Some(live) = live.filter(|_| next != air) {
            next = live.update_shape(self, pos, next, side);
        }
        if next == state || self.holds_back(pos, next) {
            return;
        }
        if next == air {
            self.broke(pos, state);
            self.changed.broken.push((pos, state));
        }
        // As vanilla's `updateOrDestroy`: a block that only changes its shape tells no
        // neighbour.
        let updates = if live.is_some() && next != air {
            Flags::SHAPES
        } else {
            Flags::ALL
        };
        let next = self.left_behind(state, next);
        self.change(pos, next, updates);
    }
}
