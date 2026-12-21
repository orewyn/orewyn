//! The client checks of the Loam anti-cheat: `anticheat:client` reads what
//! each client said in configuration on its first tick in play, kicks a
//! cheat client that names itself and logs a spoofed or odd one. The rules
//! are in [`client`], as plain code; this file only joins them to the host.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod client;

use alloc::vec::Vec;

use client::{Finding, Hello};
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
            if let Some(finding) = client::judge(hello) {
                act(ctx, player, &info.brand, &finding);
            }
        }
    }
}

/// Logs a finding, and kicks for a cheat client.
fn act(ctx: &mut Ctx, player: PlayerHandle, brand: &str, finding: &Finding) {
    ctx.warn(format!(
        "anti-cheat: {player:?} with brand {brand:?}: {finding:?}"
    ));
    if finding.kicks() {
        let _ = ctx.kick(player, "Cheat clients are not allowed on this server.");
    }
}
