//! Players and ender pearls go through end gateways that have an exit (issue #1280).

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::building::{joined, passes, sees, start, state, world};
use common::holds::given;
use common::movement::teleport;
use common::worlds::{nothing_for, seen, seen_for_ticks, seen_until, until};

/// An instance with Ann on the ground and a gateway at `at` with the block entity `data`.
async fn gateway(at: [i32; 3], data: &str) -> (Instance, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    let [x, y, z] = at;
    instance.command(&format!("setblock {x} {y} {z} end_gateway{data}"));
    passes(&mut ann, at, "end_gateway").await;
    (instance, ann)
}

pub(crate) fn teleports(got: &[Seen]) -> Vec<(f64, f64, f64)> {
    let position = |s: &Seen| match s {
        Seen::Teleport { position, .. } => Some(*position),
        _ => None,
    };
    got.iter().filter_map(position).collect()
}

/// Moves the client into a gateway, and returns what it sees until it is teleported away.
async fn enter(client: &mut TestClient, at: (f64, f64, f64)) -> Vec<Seen> {
    client.move_to(at.0, at.1, at.2).await.unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    until(client, read, |got| !teleports(got).is_empty()).await
}

fn flashed(got: &[Seen], at: (i32, i32, i32)) -> bool {
    got.iter()
        .any(|s| matches!(s, Seen::BlockEvent(pos, 1, 0, _) if *pos == at))
}

#[tokio::test]
async fn a_gateway_takes_a_player_to_its_exact_exit_and_shows_its_beam() {
    let data = "{exit_portal:[20,70,20],ExactTeleport:1b}";
    let (instance, mut ann) = gateway([3, 63, 0], data).await;
    let got = enter(&mut ann, (3.5, 63.0, 0.5)).await;
    assert_eq!(teleports(&got), [(20.5, 70.0, 20.5)], "{got:?}");
    assert!(flashed(&got, (3, 63, 0)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_an_exact_exit_a_player_comes_out_on_the_highest_block_nearby() {
    let (instance, mut ann) = gateway([3, 63, 0], "{exit_portal:[20,64,20]}").await;
    // A block above the ground, two blocks from the exit, and bedrock that does not count.
    instance.command("setblock 22 68 21 stone");
    instance.command("setblock 18 75 20 bedrock");
    let set = [
        ([22, 68, 21], state("stone")),
        ([18, 75, 20], state("bedrock")),
    ];
    sees(&mut ann, &set).await;
    let got = enter(&mut ann, (3.5, 63.0, 0.5)).await;
    assert_eq!(teleports(&got), [(22.5, 69.0, 21.5)], "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_gateway_rests_for_two_seconds_after_something_entered_it() {
    let data = "{exit_portal:[20,70,20],ExactTeleport:1b}";
    let (instance, mut ann) = gateway([3, 63, 0], data).await;
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(0.5, 63.0, 3.5).await.unwrap();
    seen(&mut bob, 300).await;
    let got = enter(&mut ann, (3.5, 63.0, 0.5)).await;
    assert_eq!(teleports(&got).len(), 1, "{got:?}");
    bob.move_to(3.5, 63.0, 0.5).await.unwrap();
    let got = seen_for_ticks(&instance, &mut bob, 10).await;
    assert!(teleports(&got).is_empty(), "{got:?}");
    // It is open again, and takes who still stands in it.
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut bob, read, |got| !teleports(got).is_empty()).await;
    assert_eq!(teleports(&got), [(20.5, 70.0, 20.5)], "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_gateway_without_an_exit_leads_nowhere() {
    let (instance, mut ann) = gateway([3, 63, 0], "{Age:500L}").await;
    ann.move_to(3.5, 63.0, 0.5).await.unwrap();
    let got = seen_until(&mut ann, |_, got| flashed(got, (3, 63, 0))).await;
    assert!(teleports(&got).is_empty(), "{got:?}");
    assert!(flashed(&got, (3, 63, 0)), "{got:?}");
    let later = seen_for_ticks(&instance, &mut ann, 20).await;
    assert!(teleports(&later).is_empty(), "{later:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ender_pearl_takes_its_thrower_through_a_gateway() {
    let data = "{exit_portal:[20,66,20],ExactTeleport:1b}";
    let (instance, mut ann) = gateway([0, 64, -3], data).await;
    given(&instance, &mut ann, "Ann", "ender_pearl").await;
    // North, into the gateway at the height of her eyes.
    ann.use_item(InteractionHand::MainHand, (180.0, 0.0), 1)
        .await
        .unwrap();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut ann, read, |got| !teleports(got).is_empty()).await;
    let to = teleports(&got);
    let [(x, y, z)] = to[..] else {
        panic!("one landing: {got:?}");
    };
    assert!((x - 20.5).abs() < 0.01 && (z - 20.5).abs() < 0.01, "{to:?}");
    assert!((63.0..65.0).contains(&y), "{to:?}");
    nothing_for(&mut ann, 2000, teleport).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_gateway_that_a_feature_generated_takes_a_player_to_its_exit() {
    let (instance, mut ann) = gateway([0, 80, 0], "").await;
    // The gateway of the outer islands, which leads back to the main one.
    instance.command("place feature minecraft:end_gateway_return 3 63 0");
    passes(&mut ann, [3, 63, 0], "end_gateway").await;
    let got = enter(&mut ann, (3.5, 63.0, 0.5)).await;
    assert_eq!(teleports(&got), [(100.5, 50.0, 0.5)], "{got:?}");
    instance.shutdown().await;
}
