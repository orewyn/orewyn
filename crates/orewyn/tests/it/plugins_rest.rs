//! `orewyn:player/sleep`, `wake` and `respawn-point`: plugins hear them and refuse them
//! (issue #737).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use crate::common;
use common::beds::{HEAD, bed, said, stand, teleported};
use common::building::{providers, world};
use common::clients::only;
use common::plugins::{self, Dir};
use common::worlds::seen;

/// Instance, world and region scope.
const SCOPES: [&str; 3] = ["", "scope = \"world\"", "scope = \"region\""];

/// Ann beside a red bed at night, with only the plugin `id`.
async fn at_night(dir: &Dir) -> (Instance, TestClient) {
    let config = plugins::config(dir, &world("survival", 0.5, None));
    common::logs::capture();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let mut ann = stand(&instance, "Ann", 0.5).await;
    // A second player keeps the night from being skipped.
    let _bob = stand(&instance, "Bob", 1.5).await;
    bed(&instance, "red_bed");
    instance.command("time set night");
    seen(&mut ann, 300).await;
    (instance, ann)
}

#[tokio::test]
async fn a_refused_player_neither_lies_down_nor_gets_a_respawn_point() {
    for scope in SCOPES {
        let dir = only("test:rest-stop", scope);
        let (instance, mut ann) = at_night(&dir).await;
        ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
        let got = seen(&mut ann, 800).await;
        assert!(!said(&got, "block.minecraft.set_spawn"), "{got:?}");
        assert!(!said(&got, "sleep.players_sleeping(1,2)"), "{got:?}");
        assert_eq!(teleported(&got), None, "{got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_hears_of_rest_and_keeps_a_sleeper_who_asks_to_get_up() {
    for scope in SCOPES {
        let dir = only("test:rest-keep", scope);
        let (instance, mut ann) = at_night(&dir).await;
        ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
        let got = seen(&mut ann, 800).await;
        assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
        assert!(said(&got, "point [2, 63, 0]"), "{got:?}");
        assert!(said(&got, "lay down"), "{got:?}");

        // The cancel keeps Ann in bed.
        ann.leave_bed().await.unwrap();
        let got = seen(&mut ann, 800).await;
        assert_eq!(teleported(&got), None, "{got:?}");

        // Day is not refused, and the plugin hears why Ann got up.
        instance.command("time set day");
        let got = seen(&mut ann, 800).await;
        assert!(said(&got, "wake Day"), "{got:?}");
        assert!(teleported(&got).is_some(), "{got:?}");

        // A bed that is gone cannot be kept, whatever the plugin says.
        instance.command("time set night");
        seen(&mut ann, 300).await;
        ann.use_item_on(HEAD, BlockFace::Up, 2).await.unwrap();
        seen(&mut ann, 800).await;
        instance.command("setblock 2 63 0 air");
        let got = seen(&mut ann, 800).await;
        assert!(said(&got, "wake BedGone"), "{got:?}");
        assert!(teleported(&got).is_some(), "{got:?}");
        instance.shutdown().await;
    }
}
