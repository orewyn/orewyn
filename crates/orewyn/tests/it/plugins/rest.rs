//! `orewyn:player/wake` and `respawn-point`: plugins hear them and refuse them
//! (issue #737).

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use crate::respawn_points::NETHER;
use common::beds::{HEAD, bed, said, stand, teleported};
use common::building::{handled, passes, seen_until_ack, start_plugins, world};
use common::clients::{only, only_in};
use common::plugins::{self, Dir};
use common::worlds::{nothing_for, seen_until};

/// Ann in the Nether beside a charged respawn anchor, with the plugins of `dir`.
async fn at_anchor(dir: &Dir) -> (Instance, TestClient) {
    common::logs::capture();
    let instance = start_plugins(dir, NETHER).await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    scene::block(&instance, [2, 63, 0], "respawn_anchor[charges=2]");
    passes(&mut ann, HEAD, "respawn_anchor[charges=2]").await;
    (instance, ann)
}

#[tokio::test]
async fn a_refused_player_gets_no_respawn_point() {
    let dir = scene::add(only("test:rest-stop"));
    let (instance, mut ann) = at_anchor(&dir).await;
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = seen_until_ack(&mut ann, 1).await;
    assert!(!said(&got, "block.minecraft.set_spawn"), "{got:?}");
    let set = |s: &Seen| said(std::slice::from_ref(s), "block.minecraft.set_spawn");
    nothing_for(&mut ann, 800, set).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_hears_of_a_respawn_point() {
    let dir = scene::add(only("test:rest-keep"));
    let (instance, mut ann) = at_anchor(&dir).await;
    ann.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let lines = ["block.minecraft.set_spawn", "point [2, 63, 0]"];
    let got = seen_until(&mut ann, |_, got| lines.iter().all(|l| said(got, l))).await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(said(&got, "point [2, 63, 0]"), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_keeps_a_sleeper_who_asks_to_get_up() {
    let packages = plugins::packages_of(&["orewyn_test_clients", "orewyn_test_napper"]);
    let dir = scene::add(only_in(packages, "test:rest-keep"));
    common::logs::capture();
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = stand(&instance, "Ann", 0.5).await;
    bed(&instance, "red_bed");
    ann.command("nap sleep").await.unwrap();
    seen_until(&mut ann, |_, got| said(got, "done sleep")).await;

    // The cancel keeps Ann in bed.
    ann.leave_bed().await.unwrap();
    let got = handled(&mut ann).await;
    assert_eq!(teleported(&got), None, "{got:?}");
    let moved = |s: &Seen| matches!(s, Seen::Teleport { .. });
    nothing_for(&mut ann, 800, moved).await;

    // A bed that is gone cannot be kept, whatever the plugin says.
    scene::block(&instance, [2, 63, 0], "air");
    let up = |_: &TestClient, got: &[Seen]| said(got, "wake BedGone") && teleported(got).is_some();
    let got = seen_until(&mut ann, up).await;
    assert!(said(&got, "wake BedGone"), "{got:?}");
    assert!(teleported(&got).is_some(), "{got:?}");
    instance.shutdown().await;
}
