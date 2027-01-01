//! The test plugin of `orewyn:player/exertion`: it takes food from a player that sprints,
//! starves one that jumps and takes the saturation of one that is hurt.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:hunger")]
#[derive(Default)]
struct Hunger;

#[orewyn::handlers(id = "test:hunger")]
impl Hunger {
    #[orewyn::react("orewyn:player/exertion")]
    fn exerted(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerExertion>) {
        let e = &r.event;
        // The amounts show in what the client is told: ten food for each exhaustion of
        // sprinting, and eighty damage for each of jumping.
        if e.sprint > 0.0 {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a small positive number"
            )]
            let food = (e.sprint * 10.0 + 0.5) as u32;
            let _ = ctx.set_food(e.player, 10 + food);
        }
        if e.jump > 0.0 {
            let _ = ctx.damage_player(e.player, "starve", e.jump * 80.0);
        }
        if e.hurt > 0.0 {
            let _ = ctx.set_saturation(e.player, 0.0);
        }
    }
}
