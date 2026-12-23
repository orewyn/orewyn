//! A plugin whose scope declaration is wrong, on purpose.
//!
//! Every 10 ticks it tells each player how many players it can see. That is a property of the
//! scope the plugin runs at, so the answer changes when the host splits it per region.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use orewyn::prelude::*;

#[orewyn::plugin]
struct WrongScope {
    ticks: u32,
}

#[orewyn::handlers]
impl WrongScope {
    /// Every 10 ticks, tell each player how many players this copy can see.
    #[orewyn::tick]
    fn count(&mut self, ctx: &mut Ctx) {
        self.ticks += 1;
        if self.ticks % 10 != 0 {
            return;
        }
        let here: alloc::vec::Vec<PlayerHandle> =
            ctx.query("players").map(|q| q.players().collect()).unwrap_or_default();
        let count = here.len();
        for player in here {
            let _ = ctx.tell(player, &text!("{} players here", count).plain_text());
        }
    }
}
