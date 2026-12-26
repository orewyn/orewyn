//! The test plugin of claimed blocks: each random tick of wheat grows it by one stage, and the
//! crop says how many calls and ticks it saw once it is ripe.
#![no_std]

use orewyn::blocks::Level;
use orewyn::prelude::*;

/// The stages of wheat.
const STAGES: u32 = 8;

#[orewyn::plugin(id = "test:crops")]
#[derive(Default)]
struct Crops {
    /// The state of wheat at stage 0, once asked for; the others follow it. The block states
    /// are not there yet when the plugin starts.
    seedling: Option<u32>,
}

#[orewyn::handlers(id = "test:crops")]
impl Crops {
    #[orewyn::random_tick]
    fn grow(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
        if self.seedling.is_none() {
            self.seedling = ctx.block_state("minecraft:wheat[age=0]").ok().map(|s| s.0);
        }
        let (Some(BlockState(state)), Some(seedling)) = (level.get(at), self.seedling) else {
            return;
        };
        let Some(age) = state.checked_sub(seedling).filter(|&a| a < STAGES - 1) else {
            return;
        };
        if let Err(e) = level.set(at, BlockState(state + 1)) {
            ctx.warn(format!("crops could not grow: {e}"));
        } else if age + 2 == STAGES {
            ctx.info("crops ripened a wheat");
        }
    }
}
