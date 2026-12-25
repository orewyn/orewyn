//! The test plugin of `orewyn:player/connection`: it says the figures of each tick of each
//! player's connection to that player.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:health")]
#[derive(Default)]
struct Health;

#[orewyn::handlers(id = "test:health")]
impl Health {
    #[orewyn::react("orewyn:player/connection")]
    fn figures(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerConnection>) {
        let c = &r.event;
        let text = format!(
            "health moves {} other {} bytes {} burst {} stale {} unasked {} invalid {} budget {}",
            c.moves,
            c.other,
            c.bytes,
            c.burst,
            c.stale_moves,
            c.unasked_replies,
            c.invalid,
            c.budget_used
        );
        let _ = ctx.tell(c.player, &text);
    }
}
