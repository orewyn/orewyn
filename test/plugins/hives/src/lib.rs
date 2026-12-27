//! A plugin that runs a hive: it takes bees in and lets them out (issue #2361).
#![no_std]

use orewyn::cmd::Entity;
use orewyn::prelude::*;

#[orewyn::plugin(id = "test:hives")]
#[derive(Default)]
struct Hives;

/// The world and the hive of the test.
const WORLD: &str = "orewyn:world";
const HIVE: [i32; 3] = [2, 63, 0];

#[orewyn::handlers(id = "test:hives")]
impl Hives {
    #[orewyn::command("take <bees:entities>")]
    fn take(&mut self, ctx: &mut Ctx, _: &Command, bees: &[Entity]) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        for bee in bees {
            ctx.take_into_hive(world, HIVE, bee.uuid.parse()?, 600)?;
        }
        Ok(())
    }

    #[orewyn::command("free")]
    fn free(&mut self, ctx: &mut Ctx, _: &Command) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        ctx.release_from_hive(world, HIVE, 0, [2.5, 64.0, 2.5], true)
    }
}
