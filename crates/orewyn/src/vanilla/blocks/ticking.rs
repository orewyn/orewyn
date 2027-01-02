//! What the block hooks take from the families of blocks.

use crate::vanilla::worldgen::features::flag;
use orewyn_shared::world::behaviour::{BlockView, Effect, Lid, Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use super::families::{self, fluid};
use super::family::family;
use super::{VanillaBlocks, sounds, weather};

impl VanillaBlocks {
    /// Whether random ticks matter to a state.
    pub(super) fn has_random_ticks(&self, state: u32) -> bool {
        self.lit_ore(state)
    }

    pub(super) fn effect_of_change(&self, old: u32, new: u32) -> Option<Effect> {
        let w = self.world(&Nowhere);
        (self.known(old) && self.known(new))
            .then(|| sounds::change_effect(&w, &self.data.sounds, old, new))?
    }

    pub(super) fn effect_of_break(&self, state: u32) -> Option<Effect> {
        let w = self.world(&Nowhere);
        self.known(state).then(|| sounds::break_effect(&w, state))?
    }

    pub(super) fn lid_of(&self, state: u32, open: bool) -> Option<Lid> {
        let w = self.world(&Nowhere);
        self.known(state)
            .then(|| sounds::lid(&w, &self.data.sounds, state, open))?
    }

    /// The fluid of a state, which does not depend on the world.
    pub(super) fn fluid_id(&self, state: u32) -> Option<&'static str> {
        if !self.known(state) {
            return None;
        }
        fluid::Fluid::of(&self.world(&Nowhere), state).map(|f| f.kind.block())
    }

    pub(super) fn flow_due(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
    ) -> Option<(u32, TickPriority)> {
        self.known(state)
            .then(|| fluid::tick_after_update(&self.world(view), pos, state))?
    }

    pub(super) fn flow(&self, view: &dyn BlockView, pos: Pos, state: u32) -> Reaction {
        if !self.known(state) {
            return Reaction::default();
        }
        fluid::tick(&self.world(view), pos, state)
    }

    /// Whether the state is redstone ore that a touch lit, which a random tick puts out.
    pub(super) fn lit_ore(&self, state: u32) -> bool {
        let states = &self.data.states;
        self.known(state)
            && states.is_class(state, "RedStoneOreBlock")
            && states.get(state, "lit") == Some("true")
    }

    /// The random tick of lit redstone ore at `pos`.
    pub(super) fn put_out(&self, view: &dyn BlockView, pos: Pos, state: u32) -> Reaction {
        let dark = self.world(view).with(state, "lit", "false");
        Reaction {
            blocks: vec![(pos, dark)],
            ..Reaction::default()
        }
    }

    pub(super) fn random_ticked(&self, view: &dyn BlockView, pos: Pos, state: u32) -> Reaction {
        if self.lit_ore(state) {
            return self.put_out(view, pos, state);
        }
        Reaction::default()
    }

    pub(super) fn scheduled_ticked(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        random: &mut TickRandom,
    ) -> Reaction {
        let w = self.world(view);
        family(&w, state).scheduled_tick(&w, pos, state, random)
    }

    /// Ice and snow form and cauldrons fill.
    pub(super) fn weathered(
        &self,
        view: &dyn BlockView,
        top: Pos,
        random: &mut TickRandom,
    ) -> Reaction {
        weather::tick(&self.world(view), top, random)
    }

    /// Whether the registry has the state.
    pub(super) fn known(&self, state: u32) -> bool {
        (state as usize) < self.data.states.len()
    }

    pub(super) fn changed(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        placed: bool,
    ) -> Vec<(Pos, u32)> {
        if !self.known(state) {
            return Vec::new();
        }
        fluid::changed(&self.world(view), pos, state, placed)
    }

    /// The family of a block, as `coverage.txt` names it: the Java class that picks its rules,
    /// or `plain`. `None` for an unknown block.
    #[must_use]
    // test surface: tests hold `coverage.txt` to the rules that run.
    pub fn family_of(&self, block: &str) -> Option<&'static str> {
        let state = self.data.states.default_state(block)?;
        let row = families::of(&self.data.families, state);
        Some(row.map_or("plain", |(class, _)| class))
    }
}

/// A view with no blocks, for what only a state says.
pub(super) struct Nowhere;

impl BlockView for Nowhere {
    fn state(&self, _pos: Pos) -> Option<u32> {
        None
    }
}

impl VanillaBlocks {
    /// The state of a block after its neighbour on `side` changed to `neighbour`.
    pub(super) fn shaped(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        side: Side,
        neighbour: u32,
    ) -> u32 {
        let w = self.world(view);
        if state as usize >= w.data.states.len() || neighbour as usize >= w.data.states.len() {
            return state;
        }
        let rules = family(&w, state);
        let next = rules.update(&w, pos, state, side, neighbour);
        if !w.data.states.has(next, flag::AIR)
            && rules.breaks_unsupported()
            && !rules.survives(&w, pos, next)
        {
            return w.data.air;
        }
        next
    }
}
