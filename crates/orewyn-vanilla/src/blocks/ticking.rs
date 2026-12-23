//! What the block hooks take from the growth rules.

use orewyn_world::behaviour::{BlockView, Held, ItemUse, Pos, Used};
use orewyn_world::ticks::TickRandom;

use super::VanillaBlocks;
use super::families::growth::{self, Cx, Dice};

impl VanillaBlocks {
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
        growth::bonemeal(cx, &mut Dice(random)).map_or(Used::NotMine, |reaction| Used::Done {
            reaction,
            held: Held::UseOne,
        })
    }
}
