//! `orewyn:player/portal`: a plugin hears of a player in a portal, with the world that it
//! leads to, and runs the travel itself (milestone 0.2.3).

use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use crate::common;
use common::building::{joined, state};
use common::clients::only;
use common::plugins;
use common::portals::{becomes, click, start, worlds};
use common::worlds::{message, nothing_for, seen_until};

/// Enters an end portal: the plugin says `told`, and the player stays.
async fn enter_end_portal(plugin: &str, told: &str) {
    let save = tempfile::tempdir().unwrap();
    let dir = only(plugin);
    let config = plugins::config(&dir, &worlds(&save.path().join("world"), "creative"));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    click(&mut ann, "blaze_rod", [0, 62, 4], BlockFace::Up).await;
    becomes(&mut ann, [0, 63, 4], state("end_portal")).await;
    ann.move_to(0.5, 63.0, 4.5).await.unwrap();
    let told = message(told);
    let travels = |s: &Seen| matches!(s, Seen::Respawn { .. });
    let got = seen_until(&mut ann, |_, got| got.contains(&told)).await;
    assert!(!got.iter().any(travels), "{got:?}");
    nothing_for(&mut ann, 3000, travels).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_portal_names_the_linked_world_and_travels_nowhere_by_itself() {
    let told = "End portal would lead to orewyn:end";
    enter_end_portal("test:portal-watch", told).await;
}

#[tokio::test]
async fn the_core_does_not_travel_to_the_world_that_a_plugin_sets() {
    let told = "End portal to orewyn:nether";
    enter_end_portal("test:portal-send", told).await;
}
