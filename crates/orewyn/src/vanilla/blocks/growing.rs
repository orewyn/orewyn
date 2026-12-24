//! Bone meal and whole trees, on their own: for a use, a dispenser and a plugin.

use orewyn_shared::world::behaviour::{BONE_MEAL, BlockView, Effect, Growing, Grows, Pos};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::VanillaBlocks;
use super::families::growth::{self, Cx, Dice};

impl VanillaBlocks {
    /// One dose of bone meal on the block at `pos`; `None` where it does nothing.
    pub(super) fn meal(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        random: &mut TickRandom,
    ) -> Option<Reaction> {
        let state = view.state(pos).unwrap_or(self.data.air);
        if state as usize >= self.data.states.len() {
            return None;
        }
        let cx = Cx {
            w: self.world(view),
            trees: &self.trees,
            pos,
            state,
        };
        let mut reaction = growth::bonemeal(cx, &mut Dice(random))?;
        // Vanilla shows it also when the roll to grow fails.
        let particles = Effect::Level {
            event: BONE_MEAL,
            data: 15,
        };
        reaction.effects.push((pos, particles));
        Some(reaction)
    }

    /// The whole tree of the block at `pos`; `None` where no tree grows from it.
    fn tree(&self, view: &dyn BlockView, pos: Pos, random: &mut TickRandom) -> Option<Reaction> {
        let state = view
            .state(pos)
            .filter(|&s| (s as usize) < self.data.states.len())?;
        let cx = Cx {
            w: self.world(view),
            trees: &self.trees,
            pos,
            state,
        };
        growth::tree_now(cx, &mut Dice(random))
    }
}

impl Grows for VanillaBlocks {
    fn grow_now(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        how: Growing,
        random: &mut TickRandom,
    ) -> Option<Reaction> {
        match how {
            Growing::BoneMeal => self.meal(view, pos, random),
            Growing::Tree => self.tree(view, pos, random),
        }
    }
}
