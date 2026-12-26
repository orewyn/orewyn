//! The smallest useful plugin: it sets the MOTD of the server list.
//!
//! - one event handler with a Set decision (`ping`),
//! - one shared component (`acme:template/seen`, in `orewyn.toml`),
//! - one query (`players`) and a system that writes the component.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::prelude::*;

const SEEN: &str = "acme:template/seen";

/// The plugin. Its state lives in this struct; it must be `Default`.
#[orewyn::plugin]
struct Template {
    pings: u32,
}

#[orewyn::handlers]
impl Template {
    /// Every server list request asks the plugins for a MOTD.
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        self.pings += 1;
        let seen: u32 = ctx
            .query("players")
            .map_or(0, |q| q.column::<u32>(SEEN).iter().sum());
        Decisions::new().set_motd(text!("Ping {}, {} visits so far", self.pings, seen).color("gold"))
    }

    /// A system: it runs each tick that has no events to decide.
    #[orewyn::tick]
    fn count_visits(&mut self, ctx: &mut Ctx) {
        // New players start at 1, players that have the component go up by 1.
        let fresh = ctx.query("fresh").map_or(0, |q| q.rows());
        let _ = ctx.write("fresh", SEEN, &alloc_vec(1, fresh));
        let next: Vec<u32> = ctx
            .query("players")
            .map(|q| q.column::<u32>(SEEN).iter().map(|n| n.saturating_add(1)).collect())
            .unwrap_or_default();
        let _ = ctx.write("players", SEEN, &next);
    }
}

fn alloc_vec(value: u32, len: usize) -> Vec<u32> {
    vec![value; len]
}
