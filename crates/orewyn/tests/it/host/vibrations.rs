//! `host:vibrations`: a plugin listens at a block and at a mob and hears what Ann does with
//! vanilla's frequency and delay, unless she sneaks or wool keeps it quiet, and Ann sees
//! the vibration fly.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{HOTBAR, dig, item, joined, place, providers, seen_until_ack, world};
use crate::common::worlds::seen;
use crate::common::{logs, plugins};

/// The directory of the package is last: the instance unloads a plugin whose package goes.
async fn start() -> (Instance, TestClient, plugins::Dir) {
    logs::capture();
    let dir = plugins::package_of("orewyn_test_vibrations");
    let config = world("creative", 0.5, None)
        .replace("generator", "physics = \"vanilla:physics\"\ngenerator");
    let config = plugins::config(&dir, &config);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    ann.command("listen").await.unwrap();
    seen(&mut ann, 1000).await;
    (instance, ann, dir)
}

/// What the plugin told of what it heard.
fn heard(got: &[Seen]) -> Vec<String> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Message(m) => m.strip_prefix("heard ").map(str::to_owned),
            _ => None,
        })
        .collect()
}

fn particles(got: &[Seen]) -> Vec<&str> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Particles(p, ..) if p.starts_with("Vibration") => Some(p.as_str()),
            _ => None,
        })
        .collect()
}

/// Walks east along the line z = 0.5 in quarter blocks, one each tick.
async fn walk(ann: &mut TestClient, from: f64, quarters: u8) -> Vec<Seen> {
    let mut got = Vec::new();
    for i in 1..=quarters {
        let x = from + f64::from(i) * 0.25;
        ann.move_to(x, 63.0, 0.5).await.unwrap();
        got.extend(seen(ann, 60).await);
    }
    got.extend(seen(ann, 1500).await);
    got
}

#[tokio::test]
async fn steps_and_landings_reach_those_in_range_unless_she_sneaks() {
    let (instance, mut ann, _dir) = start().await;
    let got = walk(&mut ann, 0.5, 8).await;
    let told = heard(&got);
    assert!(
        told.iter()
            .any(|h| h.starts_with("1 Step 1 from") && h.ends_with("by player")),
        "{told:?} {:#?}",
        logs::lines()
    );
    assert!(told.iter().all(|h| !h.starts_with("3 ")), "{told:?}");
    let shown = particles(&got);
    assert!(
        shown
            .iter()
            .any(|p| p.contains("Block") && p.contains("arrival_in_ticks")),
        "{shown:?}"
    );

    ann.move_in_air(2.5, 64.0, 0.5).await.unwrap();
    seen(&mut ann, 100).await;
    ann.move_to(2.5, 63.0, 0.5).await.unwrap();
    let told = heard(&seen(&mut ann, 1500).await);
    assert!(
        told.iter().any(|h| h.starts_with("1 HitGround 2 from 5")),
        "{told:?}"
    );

    ann.sneak(true).await.unwrap();
    seen(&mut ann, 200).await;
    let got = walk(&mut ann, 2.5, 8).await;
    assert_eq!(heard(&got), Vec::<String>::new(), "a sneaker is not heard");
    assert_eq!(particles(&got), Vec::<&str>::new());
    instance.shutdown().await;
}

#[tokio::test]
async fn the_mob_hears_from_its_head_and_a_removed_listener_hears_nothing() {
    let (instance, mut ann, _dir) = start().await;
    ann.command("deaf").await.unwrap();
    seen(&mut ann, 500).await;
    place(&mut ann, "stone", [0, 62, 4], 1).await;
    let mut got = seen_until_ack(&mut ann, 1).await;
    got.extend(seen(&mut ann, 1500).await);
    let told = heard(&got);
    assert_eq!(
        told,
        ["2 BlockPlace 13 from 8 by player"],
        "{:#?}",
        logs::lines()
    );
    let shown = particles(&got);
    assert!(shown.iter().any(|p| p.contains("Entity")), "{shown:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn blocks_and_chests_are_heard_and_wool_keeps_them_quiet() {
    let (instance, mut ann, _dir) = start().await;
    place(&mut ann, "stone", [3, 62, 2], 1).await;
    let mut got = seen_until_ack(&mut ann, 1).await;
    got.extend(seen(&mut ann, 1500).await);
    let told = heard(&got);
    assert!(
        told.iter().any(|h| h.starts_with("1 BlockPlace 13")),
        "{told:?}"
    );

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [3, 63, 2], 2).await;
    let mut got = seen_until_ack(&mut ann, 2).await;
    got.extend(seen(&mut ann, 1500).await);
    let told = heard(&got);
    assert!(
        told.iter().any(|h| h.starts_with("1 BlockDestroy 12")),
        "{told:?}"
    );

    place(&mut ann, "white_wool", [3, 62, 2], 3).await;
    let mut got = seen_until_ack(&mut ann, 3).await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [3, 63, 2], 4).await;
    got.extend(seen_until_ack(&mut ann, 4).await);
    got.extend(seen(&mut ann, 1500).await);
    assert_eq!(heard(&got), Vec::<String>::new(), "wool is quiet");

    place(&mut ann, "chest", [3, 62, -2], 5).await;
    seen_until_ack(&mut ann, 5).await;
    seen(&mut ann, 1500).await;
    ann.set_creative_slot(HOTBAR, item("stick")).await.unwrap();
    ann.use_item_on([3, 63, -2], BlockFace::Up, 6)
        .await
        .unwrap();
    let mut got = seen_until_ack(&mut ann, 6).await;
    got.extend(seen(&mut ann, 1500).await);
    let told = heard(&got);
    assert!(
        told.iter().any(|h| h.starts_with("1 ContainerOpen 10")),
        "{told:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_shot_and_its_landing_are_heard_and_wool_between_stops_them() {
    let (instance, mut ann, _dir) = start().await;
    ann.set_creative_slot(HOTBAR, item("snowball"))
        .await
        .unwrap();
    seen(&mut ann, 300).await;
    // Flat, so that it flies longer than the sound of the throw travels.
    ann.use_item(InteractionHand::MainHand, (-90.0, 0.0), 1)
        .await
        .unwrap();
    let told = heard(&seen(&mut ann, 2000).await);
    assert!(
        told.iter().any(|h| h.starts_with("1 ProjectileShoot 3")),
        "{told:?}"
    );
    assert!(
        told.iter().any(|h| h.starts_with("1 ProjectileLand 2")),
        "{told:?}"
    );

    // A wall of wool between Ann's side and the block's listener, but not before the mob.
    for (sequence, z) in (2..).zip(-1..=1) {
        place(&mut ann, "white_wool", [5, 62, z], sequence).await;
        seen_until_ack(&mut ann, sequence).await;
    }
    seen(&mut ann, 1500).await;
    place(&mut ann, "stone", [2, 62, 1], 9).await;
    let mut got = seen_until_ack(&mut ann, 9).await;
    got.extend(seen(&mut ann, 1500).await);
    let told = heard(&got);
    assert!(told.iter().all(|h| !h.starts_with("1 ")), "{told:?}");
    assert!(
        told.iter().any(|h| h.starts_with("2 BlockPlace")),
        "{told:?}"
    );
    instance.shutdown().await;
}
