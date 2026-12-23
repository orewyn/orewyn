//! The client checks: each client says in configuration what it is. On a
//! player's first tick in play this kicks a cheat client that names itself
//! and logs a spoofed or odd one. The rules are in [`rules`], as plain code;
//! this file only joins them to the host.

pub mod rules;

use orewyn::prelude::*;
use rules::{Finding, Hello, Policy};

const CHECKED: &str = "anticheat:core/checked";

/// Checks each new player's client once. The component marks who is done.
pub(crate) fn check(ctx: &mut Ctx) {
    let Some(fresh) = ctx.query("unchecked") else {
        return;
    };
    let players: Vec<PlayerHandle> = fresh.players().collect();
    if players.is_empty() {
        return;
    }
    let settings = Settings::read(ctx);
    let _ = ctx.write("unchecked", CHECKED, &alloc::vec![1u8; players.len()]);
    for player in players {
        let Ok(info) = ctx.client_info(player) else {
            continue;
        };
        let hello = Hello {
            brand: &info.brand,
            channels: &info.channels,
            view_distance: info.view_distance,
            locale: &info.locale,
        };
        if let Some(finding) = rules::judge(hello, &settings.markers) {
            act(ctx, player, &info.brand, &finding, &settings);
        }
    }
}

/// The plugin's settings; a key that is not set, or does not parse, keeps
/// its default.
struct Settings {
    policy: Policy,
    markers: Vec<String>,
    message: String,
}

impl Settings {
    fn read(ctx: &Ctx) -> Self {
        let d = Policy::default();
        let flag = |key: &str, default: bool| ctx.setting_as(key).unwrap_or(default);
        Self {
            policy: Policy {
                cheat_client: flag("kick-cheat-clients", d.cheat_client),
                spoof: flag("kick-spoofed", d.spoof),
                no_brand: flag("kick-no-brand", d.no_brand),
                bad_settings: flag("kick-bad-settings", d.bad_settings),
            },
            markers: ctx
                .setting("markers")
                .map(|m| m.split(',').map(String::from).collect())
                .unwrap_or_default(),
            message: ctx
                .setting("kick-message")
                .unwrap_or_else(|| "Your client is not allowed on this server.".into()),
        }
    }
}

/// Logs a finding, and kicks when the policy says so.
fn act(ctx: &mut Ctx, player: PlayerHandle, brand: &str, finding: &Finding, s: &Settings) {
    ctx.warn(format!(
        "anti-cheat: {player:?} with brand {brand:?}: {finding:?}"
    ));
    if finding.kicks(&s.policy) {
        let _ = ctx.kick(player, &s.message);
    }
}
