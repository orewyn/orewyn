//! Bone meal and a whole tree on a block that a plugin claims.

use orewyn_shared::world::behaviour::{BONE_MEAL, Effect, Pos};
use orewyn_shared::world::packed;

use crate::kernel::blocks::effects::Cue;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;

impl State {
    /// The number of the plugin that claims bone meal on the block at `pos`.
    pub(crate) fn meal_owner(&self, world: &str, pos: Pos) -> Option<u16> {
        self.station(world, pos, BlockHook::BoneMeal)
    }

    /// Asks the plugin that claims `hook` of the block at `pos`: whether the block took it, or
    /// `None` where the rule of the core stands.
    fn growth_claimed(&mut self, world: &str, pos: Pos, hook: BlockHook) -> Option<bool> {
        let owner = self.station(world, pos, hook)?;
        let at = packed::block(pos.into());
        let answer = self.lend(world, owner, Ask::Grow { hook, at });
        Some(matches!(answer, Some(Done::Taken(true))))
    }

    /// Gives bone meal to the block at `pos`, if a plugin claims that of it: whether the block
    /// took it, or `None` where the rule of the core stands.
    pub(crate) fn meal_claimed(&mut self, world: &str, pos: Pos) -> Option<bool> {
        let taken = self.growth_claimed(world, pos, BlockHook::BoneMeal)?;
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

    /// Asks for the tree of the block at `pos`, if a plugin claims that of it: whether
    /// something grew, or `None` where the rule of the core stands.
    pub(crate) fn tree_claimed(&mut self, world: &str, pos: Pos) -> Option<bool> {
        let grew = self.growth_claimed(world, pos, BlockHook::GrowTree)?;
        self.run_claimed();
        Some(grew)
    }
}
