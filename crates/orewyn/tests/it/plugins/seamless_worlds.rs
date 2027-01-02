//! A plugin changes a player's world with no loading screen
//! ([ADR-3253](../../../../docs/adr/ADR-3253-plugins-change-worlds-with-no-loading-screen.md)).

use crate::common;

use common::plugins::{self, stage, world};
use common::worlds::{TWO_WORLDS, join, seen_until};
use orewyn::tools::testclient::{Seen, TestClient};

const TARGET: (f64, f64, f64) = (3.5, 80.0, 4.5);

/// The client gets the new position, the chunks of the new world and no respawn: it stays
/// in its level. A world of another dimension type still takes a respawn.
#[tokio::test]
async fn a_plugin_changes_the_world_of_a_player_with_no_respawn() {
    // The arena, unlike the lobby, has ground: grass at y -61, and at 3 in the Nether.
    let flat = format!("{TWO_WORLDS}generator = \"orewyn:flat\"\n");
    let nether = format!("{flat}type = \"minecraft:the_nether\"\n");
    for (worlds, screen, grass) in [(flat, false, -61), (nether, true, 3)] {
        let dir = stage(&[(
            "orewyn_test_worlds",
            &[world("test:world-seamless-arena", "")],
        )]);
        let instance = plugins::start(&dir, &worlds).await;
        let (mut client, _) = join(&instance, "Ann").await;
        let arrived =
            |s: &Seen| matches!(s, Seen::Teleport { position, .. } if *position == TARGET);
        let ground = |c: &TestClient| c.block_at(3, grass, 4).is_some_and(|b| b != 0);
        let done = |c: &TestClient, seen: &[Seen]| seen.iter().any(arrived) && ground(c);
        let got = seen_until(&mut client, done).await;
        let respawned = got.iter().any(|s| matches!(s, Seen::Respawn { .. }));
        assert_eq!(respawned, screen, "{got:?}");
        instance.shutdown().await;
    }
}
