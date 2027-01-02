//! The test plugin of claimed minecarts: a cart over gold rides east by a tenth of a block in
//! each tick, and every other cart is left as it is.
#![no_std]

use orewyn::blocks::{Level, Minecart};
use orewyn::prelude::*;

#[orewyn::plugin(id = "test:minecarts")]
#[derive(Default)]
struct Minecarts;

#[orewyn::handlers(id = "test:minecarts")]
impl Minecarts {
    #[orewyn::command("cart <kind:string> <x:int>")]
    fn cart(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        kind: &str,
        x: i32,
    ) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        ctx.spawn_minecart(world, kind, [f64::from(x) + 0.5, 63.0625, 2.5])
    }

    #[orewyn::minecart_tick]
    fn ride(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, carts: &mut [Minecart]) {
        let gold = ctx.block_state("minecraft:gold_block").ok();
        for cart in carts {
            let [x, y, z] = <[f64; 3]>::from(cart.position).map(|v| v as i32);
            if level.get(BlockPos::new(x, y - 1, z)) != gold {
                continue;
            }
            let [at_x, at_y, at_z] = cart.position.into();
            cart.position = [at_x + 0.1, at_y, at_z].into();
            cart.velocity = [0.1, 0.0, 0.0].into();
            cart.yaw = 90.0;
        }
    }
}
