//! The lobby's config and reloads: a bare config greets all the same, and the generator's own
//! copy survives a reload.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::lobby::{
    arrive, greeting, lit_on_clock, start_reloading, start_with_no_plugin_settings, touch_package,
};
use common::worlds::seen;
use orewyn_testclient::Seen;

/// A config that names the generator and nothing else about the plugin, as an admin writes it
/// first: the billboard and the clock are drawn all the same.
#[tokio::test]
async fn a_lobby_with_no_plugin_settings_still_greets_in_blocks() {
    let (_dir, instance) = start_with_no_plugin_settings().await;
    let (mut ann, mut got) = arrive(&instance, "Ann").await;
    let registry = common::flat::registry();
    let mut drawn = false;
    for _ in 0..24 {
        got.extend(seen(&mut ann, 250).await);
        drawn = !greeting(&ann, &registry).is_empty() && lit_on_clock(&ann, &registry) > 10;
        if drawn {
            break;
        }
    }
    assert!(drawn, "no greeting or clock: {got:?}");
    assert!(got.iter().any(|s| matches!(s, Seen::Sidebar(_))), "{got:?}");
    instance.shutdown().await;
}

/// The generator has a copy of its own, which a reload replaces.
#[tokio::test]
async fn the_island_is_still_generated_after_a_reload() {
    common::logs::capture();
    let running = start_reloading().await;
    // On a busy machine a reload can pass its budget and roll back; the next write tries
    // again.
    let mut applied = false;
    for _ in 0..6 {
        let from = common::logs::lines().len();
        touch_package(&running);
        applied = running.reload_applied(from, "example:lobby").await;
        if applied {
            break;
        }
    }
    assert!(applied);
    let (ann, _) = arrive(&running.instance, "Ann").await;
    let registry = common::flat::registry();
    let state = ann.block_at(0, 100, 0).unwrap_or(0);
    assert_eq!(registry.block_name(state), Some("minecraft:glowstone"));
    running.shutdown().await;
}
