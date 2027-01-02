//! The test plugin of chests on mounts: a lodestone with a redstone block north of it and air
//! above it puts a chest on the mob east of it, and sets gold above itself when one took it,
//! else iron.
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
    fn told(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, _source: BlockState) {
        let north = BlockPos::new(at.x, at.y, at.z - 1);
        let power = ctx.block_state("minecraft:redstone_block").ok();
        // Once while the mark is not set, so that the mark's own update is not another try.
        let above = BlockPos::new(at.x, at.y + 1, at.z);
        if level.get(north) == power
            && level.get(above) == ctx.block_state("minecraft:air").ok()
            && let Err(e) = load(ctx, level, at)
        {
            ctx.warn(alloc::format!("could not load: {e}"));
        }
    }
}
