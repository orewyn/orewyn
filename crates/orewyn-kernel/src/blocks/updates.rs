//! What one queued update does.

use orewyn_shared::world::behaviour::{BlockView, Flags, Pos, Side};

use super::neighbors::Update;
use super::write::Editor;
use orewyn_contracts::BlockHook;

impl Editor<'_> {
    pub(super) fn update(&mut self, update: Update) {
        match update {
            Update::Neighbour { pos, source, block } => {
                let Some(state) = self.chunks.state(pos) else {
                    return;
                };
                if self.note_neighbour(state, pos, block) {
                    return;
                }
                let provider = self.chunks.behaviour(state);
                let next = provider.map_or_else(Vec::new, |b| {
                    b.neighbour_changed(&self.chunks.near(), pos, state, source)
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

    /// Whether a plugin claims the neighbour changes of `state`. It is told the block that
    /// changed as that block's default state.
    fn note_neighbour(&mut self, state: u32, pos: Pos, block: u32) -> bool {
        let registry = self.chunks.registry();
        let source = registry.and_then(|r| r.default_of(block));
        let source = u64::from(source.unwrap_or_else(|| self.chunks.air()));
        let claimed = &mut self.chunks.ticks.claimed;
        claimed.note(state, BlockHook::NeighbourChange, pos, Some(source))
    }

    fn shape(&mut self, pos: Pos, side: Side) {
        let (Some(state), Some(other)) =
            (self.chunks.state(pos), self.chunks.state(side.from(pos)))
        else {
            return;
        };
        let claimed = &mut self.chunks.ticks.claimed;
        if claimed.note(state, BlockHook::Shape, pos, Some(side as u64)) {
            return;
        }
        let Some(provider) = self.chunks.behaviour(state).cloned() else {
            return;
        };
        let mut next = provider.update_shape(&self.chunks.near(), pos, state, side, other);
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
        // As in vanilla, a block that only changes its shape tells no neighbour.
        let updates = if live.is_some() && next != air {
            Flags::SHAPES
        } else {
            Flags::ALL
        };
        let next = self.left_behind(state, next);
        self.change(pos, next, updates);
    }
}
