//! A plugin that is safe at world and region scope: it tells each player when they
//! have been online for `WELCOME_TICKS` ticks. Its state is a component, so it does
//! not matter which copy of the plugin looks after a player.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::vec::Vec;

use orewyn::prelude::*;

const TICKS: &str = "acme:template/ticks";
const WELCOME_TICKS: u32 = 30;

#[orewyn::plugin]
struct Template;

#[orewyn::handlers]
impl Template {
    /// Players without the component start at 1; the others count up. A player
    /// who reaches `WELCOME_TICKS` gets one message.
    #[orewyn::tick]
    fn count(&mut self, ctx: &mut Ctx) {
        let fresh = ctx.query("fresh").map_or(0, |q| q.rows());
        let _ = ctx.write("fresh", TICKS, &alloc::vec![1u32; fresh]);
        let Some(query) = ctx.query("players") else {
            return;
        };
        let next: Vec<u32> = query.column::<u32>(TICKS).iter().map(|n| n.saturating_add(1)).collect();
        let reached: Vec<PlayerHandle> = query
            .players()
            .zip(next.iter())
            .filter(|(_, n)| **n == WELCOME_TICKS)
            .map(|(p, _)| p)
            .collect();
        let _ = ctx.write("players", TICKS, &next);
        for player in reached {
            let _ = ctx.tell(player, "Welcome, you have been here for a while.");
        }
    }
}
