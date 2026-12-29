//! A plugin puts players to bed, sets their respawn points and reads the day clock, with
//! `vanilla:sleep` and `vanilla:daylight` on or off (ADR-0589).

use crate::common::clock::count_ticks;
use crate::common::clock::{InGame, hurry};
use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use crate::common;
use common::beds::{SLEEPING, bed, poses, said, stand, teleported};
use common::building::{providers, world};
use common::plugins::{self, Dir};
use common::worlds::seen;

/// Ann and Bob beside a red bed at night, with the parts in `off` turned off.
async fn at_night(off: &[&str]) -> (Instance, Dir, TestClient, TestClient) {
    at_night_in(off, None).await
}

/// [`at_night`] with the world saved at `path`.
async fn at_night_in(off: &[&str], path: Option<&Path>) -> (Instance, Dir, TestClient, TestClient) {
    let mut dir = plugins::package_of("orewyn_test_napper");
    for part in off {
        dir = dir.toggle(part, false);
    }
    let config = plugins::config(&dir, &world("survival", 0.5, path));
    common::logs::capture();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = stand(&instance, "Ann", 0.5).await;
    let bob = stand(&instance, "Bob", 1.5).await;
    bed(&instance, "red_bed");
    instance.command("time set night");
    seen(&mut ann, 300).await;
    (instance, dir, ann, bob)
}

/// The reply to `/nap what`.
async fn nap(ann: &mut TestClient, what: &str) -> String {
    ann.command(&format!("nap {what}")).await.unwrap();
    let got = seen(ann, 700).await;
    let reply = got.iter().rev().find_map(|s| match s {
        Seen::Message(m) => Some(m.clone()),
        _ => None,
    });
    reply.unwrap_or_else(|| panic!("no reply to {what}: {got:?}"))
}

#[tokio::test]
async fn a_plugin_puts_a_player_to_bed_and_gets_it_up_without_vanillas_sleep() {
    hurry();
    let (instance, _dir, mut ann, mut bob) = at_night(&["vanilla:sleep"]).await;
    // A bed does nothing by itself.
    ann.use_item_on([1, 63, 0], BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut ann, 800).await;
    assert!(!said(&got, "block.minecraft.set_spawn"), "{got:?}");
    bob.others_in(std::time::Duration::from_millis(100))
        .await
        .unwrap();

    nap(&mut ann, "sleep").await;
    assert_eq!(nap(&mut ann, "bed").await, "bed 2 63 0");
    let others = bob.others_in(std::time::Duration::from_millis(500)).await;
    let others = others.unwrap();
    assert!(poses(&others).contains(&SLEEPING), "{others:?}");

    // Nobody counts the sleepers: the night goes on past the 100 ticks of a deep sleep.
    let got = seen(&mut ann, 6_000).await;
    assert!(!said(&got, "sleep.skipping_night"), "{got:?}");
    let day = ann.time().unwrap().1;
    assert!(day < 14_000, "{day}");

    ann.command("nap wake").await.unwrap();
    let got = seen(&mut ann, 800).await;
    assert!(teleported(&got).is_some(), "{got:?}");
    assert_eq!(nap(&mut ann, "bed").await, "bed none");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_refuses_a_bed_with_a_summoned_zombie_beside_it() {
    hurry();
    let (instance, _dir, mut ann, _bob) = at_night(&["vanilla:sleep"]).await;
    instance.command("summon zombie 3.5 63 0.5 {NoAI:1b}");
    seen(&mut ann, 300).await;
    assert_eq!(nap(&mut ann, "careful").await, "not safe");
    assert_eq!(nap(&mut ann, "bed").await, "bed none");

    instance.command("tp @e[type=zombie] 30 63 0");
    seen(&mut ann, 300).await;
    assert_eq!(nap(&mut ann, "careful").await, "lay down");
    assert_eq!(nap(&mut ann, "bed").await, "bed 2 63 0");
    instance.shutdown().await;
}

#[tokio::test]
async fn beds_work_while_the_day_stands_still() {
    let (instance, _dir, mut ann, _bob) = at_night(&["vanilla:daylight"]).await;
    ann.use_item_on([1, 63, 0], BlockFace::Up, 1).await.unwrap();
    let got = seen(&mut ann, 800).await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    assert!(said(&got, "sleep.players_sleeping(1,2)"), "{got:?}");
    assert_eq!(nap(&mut ann, "bed").await, "bed 2 63 0");
    assert_eq!(ann.time().unwrap().1, 13_000);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_reads_and_clears_a_respawn_point() {
    hurry();
    let (instance, _dir, mut ann, _bob) = at_night(&[]).await;
    assert_eq!(nap(&mut ann, "point").await, "point none");
    nap(&mut ann, "set").await;
    assert_eq!(
        nap(&mut ann, "point").await,
        "point orewyn:world 4 63 2 yaw 90 pitch 0 forced true"
    );

    ann.command("nap die").await.unwrap();
    let fought = ann.fought_in(std::time::Duration::from_millis(700)).await;
    let fought = fought.unwrap();
    assert!(
        fought.iter().any(|f| matches!(f, Fought::Died(_))),
        "{fought:?}"
    );
    ann.respawn().await.unwrap();
    let got = seen(&mut ann, 1_500).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no respawn: {got:?}"));
    // Beside the point, not at the world's spawn.
    assert!(
        (at.0 - 4.5).abs() <= 1.0 && (at.2 - 2.5).abs() <= 1.0,
        "{at:?}"
    );

    nap(&mut ann, "clear").await;
    assert_eq!(nap(&mut ann, "point").await, "point none");
    instance.shutdown().await;
}

/// Dies, respawns and gives the `(yaw, pitch)` that the client is turned to.
async fn die_and_look(ann: &mut TestClient) -> Option<(f32, f32)> {
    ann.command("nap die").await.unwrap();
    ann.fought_in(std::time::Duration::from_millis(700))
        .await
        .unwrap();
    ann.respawn().await.unwrap();
    let got = seen(ann, 1_500).await;
    got.iter().rev().find_map(|s| match s {
        Seen::Teleport { rotation, .. } => Some(*rotation),
        _ => None,
    })
}

#[tokio::test]
async fn a_plugin_keeps_the_way_a_player_looks_at_the_respawn_point_over_a_restart() {
    const POINT: &str = "point orewyn:world 4 63 2 yaw 135 pitch 20 forced true";
    hurry();
    let saved = tempfile::tempdir().unwrap();
    let path = saved.path().join("world");
    let (instance, _dir, mut ann, bob) = at_night_in(&[], Some(&path)).await;
    ann.look(135.0, 20.0).await.unwrap();
    seen(&mut ann, 300).await;
    nap(&mut ann, "here").await;
    assert_eq!(nap(&mut ann, "point").await, POINT);
    assert_eq!(die_and_look(&mut ann).await, Some((135.0, 20.0)));
    drop((ann, bob));
    instance.shutdown().await;

    let (instance, _dir, mut ann, _bob) = at_night_in(&[], Some(&path)).await;
    assert_eq!(nap(&mut ann, "point").await, POINT);
    assert_eq!(die_and_look(&mut ann).await, Some((135.0, 20.0)));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_the_dimension_and_the_clock_of_a_world() {
    let (instance, _dir, mut ann, _bob) = at_night(&[]).await;
    assert_eq!(
        nap(&mut ann, "world").await,
        "world minecraft:overworld rate 1 paused false"
    );
    instance.shutdown().await;
}
