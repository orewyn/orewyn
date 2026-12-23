//! The login gate: refuses the logins of bot attacks, on a game instance or
//! a proxy. The rules are in [`rules`], as plain code; this file only joins
//! them to the host.

pub mod rules;

use orewyn::prelude::*;

/// The limits from the settings; a key that is not set, or does not parse,
/// keeps its default.
fn limits(ctx: &Ctx) -> rules::Limits {
    let d = rules::Limits::default();
    rules::Limits {
        window: ctx.setting_as("window-ticks").unwrap_or(d.window),
        per_address: ctx.setting_as("per-address").unwrap_or(d.per_address),
        flood: ctx.setting_as("flood").unwrap_or(d.flood),
        lockdown: ctx.setting_as("lockdown-ticks").unwrap_or(d.lockdown),
        start_grace: ctx.setting_as("start-grace-ticks").unwrap_or(d.start_grace),
    }
}

/// Admits a login, or refuses it with a reason that the player reads.
pub(crate) fn decide(
    gate: &mut rules::Gate,
    ctx: &mut Ctx,
    ev: &PlayerLogin,
) -> Decisions<PlayerLogin> {
    gate.limits = limits(ctx);
    match gate.admit(ctx.tick(), &ev.remote_ip, &ev.name) {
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
