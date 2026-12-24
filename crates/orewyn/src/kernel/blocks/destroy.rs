//! Blocks that break by themselves and leave their drops.

use orewyn_shared::world::behaviour::{BlockView, Effect, Pos};

use super::effects::Cue;
use super::write::Editor;

impl Editor<'_> {
    /// Breaks the block at `pos` into its drops.
    pub(crate) fn destroy(&mut self, pos: Pos) {
        let Some(state) = self.chunks.state(pos) else {
            return;
        };
        self.changed.broken.push((pos, state));
        self.remove_broken(pos);
    }

    /// Takes the block at `pos` away with the sight and sound of its breaking; the caller
    /// sees to its drops.
    pub(crate) fn remove_broken(&mut self, pos: Pos) {
        let Some(state) = self.chunks.state(pos) else {
            return;
        };
        self.broke(pos, state);
        let left = self.left_behind(state, self.chunks.air());
        self.set(pos, left, true);
    }

    /// Drops what a falling block of `state` is worth where it breaks at `pos`.
    pub(crate) fn shatter(&mut self, pos: Pos, state: u32, event: i32) {
        let effect = Effect::Level { event, data: 0 };
        self.changed.cues.push(Cue::new(pos, effect));
        self.changed.broken.push((pos, state));
    }
}
