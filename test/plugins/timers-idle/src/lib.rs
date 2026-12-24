//! Says how often it was called until its timer ran.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin]
struct Idle {
    player: Option<PlayerHandle>,
    calls: u32,
}

#[orewyn::handlers]
impl Idle {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.player = Some(event.player);
        let _ = ctx.after("ring", 20);
    }

    /// Runs at the end of each call.
    #[orewyn::tick]
    fn called(&mut self, _ctx: &mut Ctx) {
        self.calls += 1;
    }

    #[orewyn::timer]
    fn ring(&mut self, ctx: &mut Ctx, _name: &str) {
        if let Some(p) = self.player {
            let _ = ctx.tell(p, &format!("calls before {}", self.calls));
        }
    }
}
