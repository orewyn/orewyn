//! The login gate of the orewyn anti-cheat: `anticheat:gate` decides each
//! login, on a game instance or a proxy. The rules are in [`gate`], as plain
//! code; this file only joins them to the host.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod gate;

use orewyn::prelude::*;

/// The limits from the plugin's settings; a key that is not set, or does
/// not parse, keeps its default.
fn limits(ctx: &Ctx) -> gate::Limits {
    let d = gate::Limits::default();
    gate::Limits {
        window: ctx.setting_as("window-ticks").unwrap_or(d.window),
        per_address: ctx.setting_as("per-address").unwrap_or(d.per_address),
        flood: ctx.setting_as("flood").unwrap_or(d.flood),
        lockdown: ctx.setting_as("lockdown-ticks").unwrap_or(d.lockdown),
        start_grace: ctx.setting_as("start-grace-ticks").unwrap_or(d.start_grace),
    }
}

/// Refuses logins from bursts and floods.
#[orewyn::plugin(id = "anticheat:gate")]
#[derive(Default)]
struct Gate {
    gate: gate::Gate,
}

#[orewyn::handlers(id = "anticheat:gate")]
impl Gate {
    #[orewyn::on("orewyn:player/login")]
    fn login(&mut self, ctx: &mut Ctx, ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        self.gate.limits = limits(ctx);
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
