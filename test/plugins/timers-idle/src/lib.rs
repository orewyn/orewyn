//! Says how often it was called until its timer ran.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin]
struct Idle {
    player: Option<PlayerHandle>,
    calls: u32,
}

// Written by hand, without `#[orewyn::tick]`: a tick system would have the host call the
// plugin every tick. `Handlers::tick` still runs at the end of each call that does happen.
impl orewyn::plugin::StationHandlers for Idle {}

impl orewyn::plugin::BlockHandlers for Idle {}

impl orewyn::plugin::Handlers for Idle {
    fn world_event(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.player = Some(event.player);
        let _ = ctx.after("ring", 20);
    }

    /// Runs at the end of each call.
    fn tick(&mut self, _ctx: &mut Ctx) {
        self.calls += 1;
    }

    fn timer(&mut self, ctx: &mut Ctx, _name: &str) {
        if let Some(p) = self.player {
            let _ = ctx.tell(p, &format!("calls before {}", self.calls));
        }
    }
}

impl orewyn::hooks::StateHooks for Idle {}
