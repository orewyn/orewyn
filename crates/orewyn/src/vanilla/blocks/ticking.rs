//! What the block hooks take from the growth rules.

use crate::vanilla::worldgen::features::flag;
use orewyn_shared::world::behaviour::{
    BONE_MEAL, BlockView, Effect, Held, ItemUse, Lid, Pos, Side, Used,
};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use super::families::growth::{self, Cx, Dice};
use super::families::{eyeblossom, fluid};
use super::family::family;
use super::{VanillaBlocks, sounds};

impl VanillaBlocks {
    /// Whether random ticks matter to a state.
    pub(super) fn has_random_ticks(&self, state: u32) -> bool {
        self.data.states.has(state, flag::LAVA)
            || family(&self.world(&Nowhere), state).ticks_randomly()
            || self.lit_ore(state)
            || (self.known(state) && eyeblossom::potted(&self.world(&Nowhere), state))
            || self
                .growth(&Nowhere, [0, 0, 0], state)
                .is_some_and(|(rules, cx)| rules.ticks(&cx.w, state))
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

    /// The growth rules of a state, and what they read.
    pub(super) fn growth<'a>(
        &'a self,
        view: &'a dyn BlockView,
        pos: Pos,
        state: u32,
    ) -> Option<(&'static dyn growth::Growth, Cx<'a>)> {
        if state as usize >= self.data.states.len() {
            return None;
        }
        let w = self.world(view);
        let rules = growth::rules(&w, state)?;
        let cx = Cx {
            w,
            trees: &self.trees,
            pos,
            state,
        };
        Some((rules, cx))
    }
    /// The fluid of a state, which does not depend on the world.
    pub(super) fn fluid_id(&self, state: u32) -> Option<&'static str> {
        if !self.known(state) {
            return None;
        }
        fluid::Fluid::of(&self.world(&Nowhere), state).map(fluid::Fluid::id)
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

    /// Bone meal on the clicked block.
    pub(super) fn bone_meal(
        &self,
        view: &dyn BlockView,
        used: &ItemUse<'_>,
        random: &mut TickRandom,
    ) -> Used {
        let Some((pos, ..)) = used.clicked else {
            return Used::NotMine;
        };
        let state = view.state(pos).unwrap_or(self.data.air);
        if state as usize >= self.data.states.len() {
            return Used::NotMine;
        }
        let cx = Cx {
            w: self.world(view),
            trees: &self.trees,
            pos,
            state,
        };
        let Some(mut reaction) = growth::bonemeal(cx, &mut Dice(random)) else {
            return Used::NotMine;
        };
        // Vanilla shows it also when the roll to grow fails.
        let particles = Effect::Level {
            event: BONE_MEAL,
            data: 15,
        };
        reaction.effects.push((pos, particles));
        Used::Done {
            reaction,
            held: Held::UseOne,
        }
    }

    /// The random tick of a plant that grows, or else of the block's family.
    pub(super) fn grow_or_age(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        random: &mut TickRandom,
    ) -> Reaction {
        if let Some((rules, cx)) = self.growth(view, pos, state) {
            return rules.random(cx, &mut Dice(random));
        }
        let w = self.world(view);
        family(&w, state).random_tick(&w, pos, state, random)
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
    pub fn family_of(&self, block: &str) -> Option<&'static str> {
        let state = self.data.states.default_state(block)?;
        let row = self.data.families.of(state);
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
            && !growth::breaks_later(&w, next)
        {
            return w.data.air;
        }
        next
    }
}
