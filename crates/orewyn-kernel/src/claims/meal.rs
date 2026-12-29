//! Bone meal on a block that a plugin claims.

use orewyn_shared::world::behaviour::{BONE_MEAL, BlockView, Effect, Pos};
use orewyn_shared::world::packed;

use crate::kernel::blocks::effects::Cue;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;

impl State {
    /// The number of the plugin that claims bone meal on the block at `pos`.
    pub(crate) fn meal_owner(&self, world: &str, pos: Pos) -> Option<u16> {
        let chunks = self.chunks.get(world)?;
        let state = BlockView::state(chunks, pos)?;
        chunks.ticks.claimed.owner(state, BlockHook::BoneMeal)
    }

    /// Gives bone meal to the block at `pos`, if a plugin claims that of it: whether the block
    /// took it, or `None` where the rule of the core stands.
    pub(crate) fn meal_claimed(&mut self, world: &str, pos: Pos) -> Option<bool> {
        let owner = self.meal_owner(world, pos)?;
        let at = packed::block(pos.into());
        let taken = matches!(
            self.lend(world, owner, Ask::BoneMeal { at }),
            Some(Done::Taken(true))
        );
        if taken {
            let particles = Effect::Level {
                event: BONE_MEAL,
                data: 15,
            };
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            changed.cues.push(Cue::new(pos, particles));
        }
        self.run_claimed();
        Some(taken)
    }
}
