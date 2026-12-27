//! Blocks that break by themselves and leave their drops.

use orewyn_shared::world::behaviour::{BlockView, Effect, Pos};

use super::effects::Cue;
use super::write::Editor;

impl Editor<'_> {
    /// Breaks the block at `pos` into its drops.
    pub(crate) fn destroy(&mut self, pos: Pos) {
        self.drop_loot(pos);
        self.remove_broken(pos);
    }

    /// Notes that the block at `pos` drops its loot; the caller sees to the block itself.
    pub(super) fn drop_loot(&mut self, pos: Pos) {
        if let Some(state) = self.chunks.state(pos) {
            self.changed.broken.push((pos, state));
        }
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

    /// Takes the block at `pos` away quietly and drops its loot.
    pub(crate) fn decay(&mut self, pos: Pos) {
        let Some(state) = self.chunks.state(pos) else {
            return;
        };
        self.changed.broken.push((pos, state));
        let left = self.left_behind(state, self.chunks.air());
        self.set(pos, left, true);
    }

    /// Notes the drops of a block that water, flowing in as `next`, washes away. A block that
    /// holds a fluid stays or was one; lava burns what it takes.
    pub(super) fn wash_away(&mut self, pos: Pos, next: u32) {
        let Some(old) = self.chunks.state(pos) else {
            return;
        };
        let replaced = self.chunks.block_of(old) != self.chunks.block_of(next);
        let washed = replaced && old != self.chunks.air() && !self.holds_fluid(old);
        if washed && self.holds_water(next) {
            self.changed.broken.push((pos, old));
        }
    }

    /// Drops what a falling block of `state` is worth where it breaks at `pos`.
    pub(crate) fn shatter(&mut self, pos: Pos, state: u32, event: i32) {
        let effect = Effect::Level { event, data: 0 };
        self.changed.cues.push(Cue::new(pos, effect));
        self.changed.broken.push((pos, state));
    }

    /// The fluid that the block of a state is or holds.
    fn fluid_of(&self, state: u32) -> Option<&'static str> {
        self.chunks.behaviour(state).and_then(|b| b.fluid_of(state))
    }

    /// Whether the block of a state is or holds a fluid.
    fn holds_fluid(&self, state: u32) -> bool {
        self.fluid_of(state).is_some()
    }

    /// Whether the block of a state is or holds water.
    fn holds_water(&self, state: u32) -> bool {
        self.fluid_of(state)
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
