//! `/scene` arranges what a test starts from, on public calls only: `block`, `blocks`, `give`, `item`
//! and `put`. The tests call it through `common::scene`.
#![no_std]

use orewyn::prelude::*;

// ponytail: blocks go into the default world; a `<world:world>` argument when a
// test arranges another one.
const WORLD: &str = "orewyn:world";

#[orewyn::plugin]
#[derive(Default)]
struct Scene;

#[orewyn::handlers]
impl Scene {
    /// A state is a name, with all of its properties or none, as `Ctx::block_state` takes it.
    #[orewyn::command("scene block <at:block_pos> <state:text>")]
    fn block(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        at: BlockPos,
        state: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let state = ctx.block_state(state)?;
        ctx.set_blocks(world, &[(at, state)], true)
    }

    /// One `item` into a slot of the container at `at`.
    #[orewyn::command("scene put <at:block_pos> <slot:int(0..53)> <item:item>")]
    fn put(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        at: BlockPos,
        slot: i32,
        item: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let slot = u8::try_from(slot).unwrap_or(0);
        ctx.set_container(world, at, &[(slot, Some(Item::new(item)))])
    }

    /// Two sets in one command, the first of `states` at `first`, then the second.
    #[orewyn::command("scene blocks <first:block_pos> <second:block_pos> <states:text>")]
    fn blocks(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        first: BlockPos,
        second: BlockPos,
        states: &str,
    ) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        for (at, state) in [first, second].into_iter().zip(states.split(' ')) {
            let state = ctx.block_state(state)?;
            ctx.set_blocks(world, &[(at, state)], true)?;
        }
        Ok(())
    }

    #[orewyn::command("scene give <who:player> <count:int(1..99)> <item:item>")]
    fn give(
        &mut self,
        ctx: &mut Ctx,
        _: &Command,
        who: PlayerHandle,
        count: i32,
        item: &str,
    ) -> Result<(), Error> {
        let count = u8::try_from(count).unwrap_or(1);
        ctx.give_items(who, &[Item::new(item).count(count)])
    }

    /// Lays an item on a block, which nobody picks up.
    #[orewyn::command("scene item <at:block_pos> <item:item>")]
    fn item(&mut self, ctx: &mut Ctx, _: &Command, at: BlockPos, item: &str) -> Result<(), Error> {
        let world = ctx.world(WORLD)?;
        let at = [at.x, at.y, at.z].map(f64::from);
        let at = [at[0] + 0.5, at[1], at[2] + 0.5];
        ctx.spawn_item(world, at, [0.0; 3], &Item::new(item), 32_767)
    }
}
