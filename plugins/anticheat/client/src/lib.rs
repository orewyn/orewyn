//! The client checks of the Loam anti-cheat: `anticheat:client` reads what
//! each client said in configuration on its first tick in play, kicks a
//! cheat client that names itself and logs a spoofed or odd one. The rules
//! are in [`client`], as plain code; this file only joins them to the host.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod client;

use alloc::vec::Vec;

use alloc::string::String;

use client::{Finding, Hello, Policy};
use loam::prelude::*;

const CHECKED: &str = "anticheat:client/checked";

/// Checks each new player's client once. The component marks who is done.
#[loam::plugin(id = "anticheat:client")]
struct Client;

#[loam::handlers(id = "anticheat:client")]
impl Client {
    // The SDK gives every handler `&mut self`; this plugin keeps no memory state.
    #[allow(clippy::unused_self)]
    #[loam::tick]
    fn check(&mut self, ctx: &mut Ctx) {
        let Some(fresh) = ctx.query("fresh") else {
            return;
        };
        let players: Vec<PlayerHandle> = fresh.players().collect();
        if players.is_empty() {
            return;
        }
        let settings = Settings::read(ctx);
        let _ = ctx.write("fresh", CHECKED, &alloc::vec![1u8; players.len()]);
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
            if let Some(finding) = client::judge(hello, &settings.markers) {
                act(ctx, player, &info.brand, &finding, &settings);
            }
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
