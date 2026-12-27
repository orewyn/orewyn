//! A plugin gives an end gateway without an exit its exit: it hears of what entered, and that
//! comes out there (issue #2115).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use common::building::{joined, providers, world};
use common::lists::run;
use common::plugins;
use common::worlds::{message, seen, until};

/// An instance with Ann, who hears of gateways, and a gateway without an exit at `at`. The
/// directory of the plugins must live as long as the instance.
async fn gateway(at: &str) -> (plugins::Dir, Instance, TestClient) {
    let dir = plugins::package_of("orewyn_test_portals");
    let config = plugins::config(&dir, &world("survival", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone")).await;
    let instance = instance.expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    run(&mut ann, "watch").await;
    instance.command(&format!("setblock {at} end_gateway"));
    seen(&mut ann, 500).await;
    (dir, instance, ann)
}

/// Reads until Ann is told `say`, and returns what she saw.
async fn told(ann: &mut TestClient, say: &str) -> Vec<Seen> {
    let want = message(say);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    until(ann, read, |got| got.contains(&want)).await
}

fn teleports(got: &[Seen]) -> Vec<(f64, f64, f64)> {
    let position = |s: &Seen| match s {
        Seen::Teleport { position, .. } => Some(*position),
        _ => None,
    };
    got.iter().filter_map(position).collect()
}

#[tokio::test]
async fn a_player_waits_for_the_exit_that_a_plugin_sets_and_the_gateway_keeps_it() {
    let (_dir, instance, mut ann) = gateway("3 63 0").await;
    ann.move_to(3.5, 63.0, 0.5).await.unwrap();
    let got = told(&mut ann, "a player in a gateway").await;
    assert!(teleports(&got).is_empty(), "{got:?}");
    let mut got = run(&mut ann, "open").await;
    got.extend(seen(&mut ann, 1500).await);
    assert_eq!(teleports(&got), [(20.5, 63.0, 20.5)], "{got:?}");

    // The exit is saved with the gateway, so the next visit asks nobody.
    seen(&mut ann, 2000).await;
    instance.command("tp Ann 3.5 63 0.5");
    let got = seen(&mut ann, 1500).await;
    // The command moves Ann into the gateway, which takes her on at once.
    assert_eq!(
        teleports(&got),
        [(3.5, 63.0, 0.5), (20.5, 63.0, 20.5)],
        "{got:?}"
    );
    assert!(!got.contains(&message("a player in a gateway")), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_walked_far_away_still_goes_through() {
    let (_dir, instance, mut ann) = gateway("3 63 0").await;
    ann.move_to(3.5, 63.0, 0.5).await.unwrap();
    told(&mut ann, "a player in a gateway").await;
    // Beyond the view distance, so only the wait keeps the gateway loaded.
    instance.command("tp Ann 500.5 63 500.5");
    seen(&mut ann, 2000).await;
    instance.command("open");
    let got = seen(&mut ann, 3000).await;
    assert_eq!(teleports(&got), [(20.5, 63.0, 20.5)], "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_entity_waits_for_the_exit_that_a_plugin_sets() {
    let (_dir, instance, mut ann) = gateway("3 63 0").await;
    instance.command("summon armor_stand 3.5 63 0.5");
    told(&mut ann, "armor_stand in a gateway").await;
    // From the console, so that nothing reads the move before the test does.
    instance.command("open");
    let got = ann.others_for(Duration::from_secs(2)).await.unwrap();
    let there = got.iter().any(|o| {
        matches!(o, Other::Moved { position: (x, _, z), .. }
            if (x - 20.5).abs() < 0.01 && (z - 20.5).abs() < 0.01)
    });
    assert!(there, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ender_pearl_waits_for_the_exit_that_a_plugin_sets() {
    let (_dir, instance, mut ann) = gateway("0 64 -3").await;
    instance.command("give Ann ender_pearl 1");
    seen(&mut ann, 500).await;
    // North, into the gateway at the height of her eyes.
    ann.use_item(InteractionHand::MainHand, (180.0, 0.0), 1)
        .await
        .unwrap();
    let got = told(&mut ann, "a pearl in a gateway").await;
    assert!(teleports(&got).is_empty(), "{got:?}");
    let mut got = run(&mut ann, "open").await;
    got.extend(ann.seen_for(Duration::from_secs(3)).await.unwrap());
    let to = teleports(&got);
    let [(x, _, z)] = to[..] else {
        panic!("one landing: {got:?}");
    };
    assert!((x - 20.5).abs() < 0.01 && (z - 20.5).abs() < 0.01, "{to:?}");
    instance.shutdown().await;
}
