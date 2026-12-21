//! The login gate of the Loam anti-cheat: `anticheat:gate` decides each
//! login, on a game instance or a proxy. The rules are in [`gate`], as plain
//! code; this file only joins them to the host.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod gate;

use loam::prelude::*;

/// Refuses logins from bursts and floods.
#[loam::plugin(id = "anticheat:gate")]
#[derive(Default)]
struct Gate {
    gate: gate::Gate,
}

#[loam::handlers(id = "anticheat:gate")]
impl Gate {
    #[loam::on("loam:player/login")]
    fn login(&mut self, ctx: &mut Ctx, ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        match self.gate.admit(ctx.tick(), &ev.remote_ip, &ev.name) {
            Ok(()) => Decisions::new(),
            Err(refusal) => {
                ctx.warn(format!(
                    "anti-cheat: refused {} from {}: {refusal:?}",
                    ev.name, ev.remote_ip
                ));
                Decisions::new().cancel().set_reason(refusal.reason())
            }
        }
    }
}
