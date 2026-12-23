//! The test plugin of `host:instance`: the server list says whether the
//! instance is in offline mode.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:instance")]
struct Instance;

#[orewyn::handlers(id = "test:instance")]
impl Instance {
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        let offline = ctx.offline_mode();
        Decisions::new().set_motd(text!("offline mode: {offline}"))
    }
}
