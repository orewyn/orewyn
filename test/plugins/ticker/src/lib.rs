//! Tells a player when its tick system has run twenty times after the join.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin]
struct Ticker {
    player: Option<PlayerHandle>,
    ticks: u32,
}

#[orewyn::handlers]
impl Ticker {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, _ctx: &mut Ctx, event: &WorldEvent) {
        self.player = Some(event.player);
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let Some(p) = self.player else {
            return;
        };
        self.ticks += 1;
        if self.ticks == 20 {
            let _ = ctx.tell(p, "ticked");
        }
    }
}
