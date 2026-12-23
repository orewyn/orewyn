//! Sets the MOTD of the server list to the number of players online.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::prelude::*;

#[orewyn::plugin]
struct OnlineMotd;

#[orewyn::handlers]
impl OnlineMotd {
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        let online = ctx.query("players").map_or(0, |q| q.rows());
        Decisions::new().set_motd(text!("{} players online", online))
    }
}
