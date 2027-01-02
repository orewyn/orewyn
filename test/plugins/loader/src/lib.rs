//! The test plugin of chests on mounts: a lodestone that a redstone block powers puts a chest
//! on the mob east of it, and sets gold above itself when one took it, else iron.
#![no_std]

extern crate alloc;

use orewyn::blocks::{BlockState, Level};
use orewyn::prelude::*;

#[orewyn::plugin(id = "test:loader")]
#[derive(Default)]
struct Loader;

fn load(ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) -> Result<(), Error> {
    let took = level.chest_mob(BlockPos::new(at.x + 1, at.y, at.z))?;
    let mark = if took { "gold_block" } else { "iron_block" };
    let mark = ctx.block_state(&alloc::format!("minecraft:{mark}"))?;
    level.set(BlockPos::new(at.x, at.y + 1, at.z), mark)
}

#[orewyn::handlers(id = "test:loader")]
impl Loader {
    #[orewyn::neighbour_changed]
    fn told(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, source: BlockState) {
        if ctx.block_state("minecraft:redstone_block").ok() == Some(source)
            && let Err(e) = load(ctx, level, at)
        {
            ctx.warn(alloc::format!("could not load: {e}"));
        }
    }
}
