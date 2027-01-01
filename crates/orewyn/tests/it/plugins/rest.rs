//! `orewyn:player/sleep`, `wake` and `respawn-point`: plugins hear them and refuse them
//! (issue #737).

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::beds::{HEAD, bed, said, stand, teleported};
use common::building::{handled, seen_until_ack, start_plugins, world};
use common::clients::only;
use common::holds::until_holds;
use common::plugins::Dir;
use common::worlds::{nothing_for, seen_until};

/// Ann beside a red bed at night, with only the plugin `id`.
async fn at_night(dir: &Dir) -> (Instance, TestClient) {
    common::logs::capture();
    let instance = start_plugins(dir, &world("survival", 0.5, None)).await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    // A second player keeps the night from being skipped.
    let _bob = stand(&instance, "Bob", 1.5).await;
    bed(&instance, "red_bed");
    scene::time(&instance, 13000);
    until_night(&mut ann).await;
    (instance, ann)
}

async fn until_night(ann: &mut TestClient) {
    until_holds(ann, |c| c.time().is_some_and(|(_, day)| day >= 13_000)).await;
}

#[tokio::test]
async fn a_refused_player_neither_lies_down_nor_gets_a_respawn_point() {
    let dir = scene::add(only("test:rest-stop"));
    let (instance, mut ann) = at_night(&dir).await;
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = seen_until_ack(&mut ann, 1).await;
    assert!(!said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(!said(&got, "sleep.players_sleeping(1,2)"), "{got:?}");
    assert_eq!(teleported(&got), None, "{got:?}");
    let rests = |s: &Seen| {
        let s = std::slice::from_ref(s);
        said(s, "block.minecraft.set_spawn")
            || said(s, "sleep.players_sleeping(1,2)")
            || teleported(s).is_some()
    };
    nothing_for(&mut ann, 800, rests).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_hears_of_rest_and_keeps_a_sleeper_who_asks_to_get_up() {
    let dir = scene::add(only("test:rest-keep"));
    let (instance, mut ann) = at_night(&dir).await;
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let lines = ["block.minecraft.set_spawn", "point [2, 63, 0]", "lay down"];
    let got = seen_until(&mut ann, |_, got| lines.iter().all(|l| said(got, l))).await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(said(&got, "point [2, 63, 0]"), "{got:?}");
    assert!(said(&got, "lay down"), "{got:?}");

    // The cancel keeps Ann in bed.
    ann.leave_bed().await.unwrap();
    let got = handled(&mut ann).await;
    assert_eq!(teleported(&got), None, "{got:?}");
    let moved = |s: &Seen| matches!(s, Seen::Teleport { .. });
    nothing_for(&mut ann, 800, moved).await;

    // Day is not refused, and the plugin hears why Ann got up.
    scene::time(&instance, 1000);
    let up = |why: &'static str| {
        move |_: &TestClient, got: &[Seen]| said(got, why) && teleported(got).is_some()
    };
    let got = seen_until(&mut ann, up("wake Day")).await;
    assert!(said(&got, "wake Day"), "{got:?}");
    assert!(teleported(&got).is_some(), "{got:?}");

    // A bed that is gone cannot be kept, whatever the plugin says.
    scene::time(&instance, 13000);
    until_night(&mut ann).await;
    ann.use_item_on(HEAD, BlockFace::Up, 2).await.unwrap();
    seen_until(&mut ann, |_, got| said(got, "lay down")).await;
    scene::block(&instance, [2, 63, 0], "air");
    let got = seen_until(&mut ann, up("wake BedGone")).await;
    assert!(said(&got, "wake BedGone"), "{got:?}");
    assert!(teleported(&got).is_some(), "{got:?}");
    instance.shutdown().await;
}
