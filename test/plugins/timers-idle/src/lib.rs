//! Says how often it heard the tick until its timer ran.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin]
struct Idle {
    player: Option<PlayerHandle>,
    ticks: u32,
}

// Written by hand, without `#[orewyn::tick]`: a tick system would subscribe the plugin to the
// tick. `Handlers::tick` then runs only if the host sends the event all the same.
impl orewyn::plugin::StationHandlers for Idle {}

impl orewyn::plugin::BlockHandlers for Idle {}
impl orewyn::plugin::AskHandlers for Idle {}
impl orewyn::plugin::CompostHandlers for Idle {}
impl orewyn::plugin::MinecartHandlers for Idle {}
impl orewyn::plugin::StrikeHandlers for Idle {}

impl orewyn::plugin::Handlers for Idle {
    fn world_event(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        self.player = Some(event.player);
        let _ = ctx.after("ring", 20);
    }

    fn tick(&mut self, _ctx: &mut Ctx) {
        self.ticks += 1;
    }

    fn timer(&mut self, ctx: &mut Ctx, _name: &str) {
        if let Some(p) = self.player {
            let _ = ctx.tell(p, &format!("ticks heard {}", self.ticks));
        }
    }
}

impl orewyn::hooks::StateHooks for Idle {}
