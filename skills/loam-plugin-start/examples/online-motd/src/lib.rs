//! Sets the MOTD of the server list to the number of players online.
#![no_std]
#![forbid(unsafe_code)]

use loam::prelude::*;

#[loam::plugin]
struct OnlineMotd;

#[loam::handlers]
impl OnlineMotd {
    #[loam::on("loam:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        let online = ctx.query("players").map_or(0, |q| q.rows());
        Decisions::new().set_motd(text!("{} players online", online))
    }
}
