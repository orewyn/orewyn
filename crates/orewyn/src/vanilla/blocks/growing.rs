//! Whole trees at once, for a plugin.

use orewyn_shared::world::behaviour::{BlockView, Growing, Grows, Pos};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::VanillaBlocks;
use super::families::growth::{self, Dice};

impl VanillaBlocks {
    /// The whole tree of the block at `pos`; `None` where no tree grows from it.
    fn tree(&self, view: &dyn BlockView, pos: Pos, random: &mut TickRandom) -> Option<Reaction> {
        let state = view
            .state(pos)
            .filter(|&s| (s as usize) < self.data.states.len())?;
        growth::tree_now(self.cx(view, pos, state), &mut Dice(random))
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
            // Bone meal is a plugin's: only a claimed block takes it.
            Growing::BoneMeal => None,
            Growing::Tree => self.tree(view, pos, random),
        }
    }
}
