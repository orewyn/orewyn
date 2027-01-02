//! A plugin puts players to bed, sets their respawn points and reads the day clock
//! (ADR-0589).

use crate::common::clock::count_ticks;
use crate::common::clock::hurry;
use crate::common::lists::Lists;
use crate::common::scene;
use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use common::beds::{SLEEPING, bed, died, poses, said, stand, teleported};
use common::building::{handled, joined, providers, seen_until_ack, state, world};
use common::holds::until_holds;
use common::plugins::{self, Dir};
use common::worlds::{entity_kind, fought_until, nothing_for, others_until, seen_until};

/// Ann and Bob beside a bed of `kind` at night.
pub(super) async fn at_night(kind: &str) -> (Instance, Dir, TestClient, TestClient) {
    at_night_in(kind, None).await
}

/// [`at_night`] with the world saved at `path`.
async fn at_night_in(kind: &str, path: Option<&Path>) -> (Instance, Dir, TestClient, TestClient) {
    let dir = scene::add(plugins::package_of("orewyn_test_napper"));
    let config = plugins::config(&dir, &world("survival", 0.5, path));
    common::logs::capture();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = stand(&instance, "Ann", 0.5).await;
    let bob = stand(&instance, "Bob", 1.5).await;
    bed(&instance, kind);
    scene::time(&instance, 13000);
    until_night(&mut ann).await;
    (instance, dir, ann, bob)
}

/// Waits until the client is told that it is night, as `time set night` makes it.
async fn until_night(ann: &mut TestClient) {
    until_holds(ann, |c| c.time().is_some_and(|(_, day)| day >= 13_000)).await;
}

/// The reply to `/nap what`.
pub(super) async fn nap(ann: &mut TestClient, what: &str) -> String {
    ann.command(&format!("nap {what}")).await.unwrap();
    let answers = |m: &str| match what {
        "bed" | "point" | "world" | "may" | "all" | "jumps" => m.starts_with(what),
        "careful" => m == "not safe" || m == "lay down",
        _ => m.strip_prefix("done ") == Some(what),
    };
    let reply = |s: &Seen| match s {
        Seen::Message(m) if answers(m) => Some(m.clone()),
        _ => None,
    };
    let got = seen_until(ann, |_, got| got.iter().any(|s| reply(s).is_some())).await;
    got.iter().find_map(reply).expect("a reply")
}

#[tokio::test]
async fn a_plugin_puts_a_player_to_bed_and_gets_it_up() {
    hurry();
    let (instance, _dir, mut ann, mut bob) = at_night("red_bed").await;
    // A bed does nothing by itself.
    ann.use_item_on([1, 63, 0], BlockFace::Up, 1).await.unwrap();
    let got = seen_until_ack(&mut ann, 1).await;
    assert!(!said(&got, "block.minecraft.set_spawn"), "{got:?}");
    let set_spawn = |s: &Seen| said(std::slice::from_ref(s), "block.minecraft.set_spawn");
    nothing_for(&mut ann, 800, set_spawn).await;

    nap(&mut ann, "sleep").await;
    assert_eq!(nap(&mut ann, "bed").await, "bed 2 63 0");
    let others = others_until(&mut bob, |o| poses(o).contains(&SLEEPING)).await;
    assert!(poses(&others).contains(&SLEEPING), "{others:?}");

    // Nobody counts the sleepers: the night goes on past the 100 ticks of a deep sleep.
    let skips = |s: &Seen| said(std::slice::from_ref(s), "sleep.skipping_night");
    nothing_for(&mut ann, 6_000, skips).await;
    let day = ann.time().unwrap().1;
    assert!(day < 14_000, "{day}");

    ann.command("nap wake").await.unwrap();
    let got = seen_until(&mut ann, |_, got| teleported(got).is_some()).await;
    assert!(teleported(&got).is_some(), "{got:?}");
    assert_eq!(nap(&mut ann, "bed").await, "bed none");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_refuses_a_bed_with_a_summoned_zombie_beside_it() {
    let (instance, _dir, mut ann, _bob) = at_night("red_bed").await;
    scene::summon(&instance, "zombie", [3.5, 63.0, 0.5], "{NoAI:1b}");
    let zombie = entity_kind("zombie");
    until_holds(&mut ann, |c| c.entities().any(|e| e.kind == zombie)).await;
    assert_eq!(nap(&mut ann, "careful").await, "not safe");
    assert_eq!(nap(&mut ann, "bed").await, "bed none");

    scene::teleport(&instance, "@e[type=zombie]", [30.0, 63.0, 0.0]);
    let far = |c: &TestClient| {
        c.entities()
            .any(|e| e.kind == zombie && e.position.0 > 29.0)
    };
    until_holds(&mut ann, far).await;
    assert_eq!(nap(&mut ann, "careful").await, "lay down");
    assert_eq!(nap(&mut ann, "bed").await, "bed 2 63 0");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_straw_bed_falls_apart_after_use() {
    let (instance, _dir, mut ann, _bob) = at_night("straw_bed").await;
    nap(&mut ann, "sleep").await;
    assert_eq!(nap(&mut ann, "bed").await, "bed 2 63 0");
    ann.leave_bed().await.unwrap();
    let air = state("air");
    until_holds(&mut ann, |c| {
        c.block_at(2, 63, 0) == air && c.block_at(1, 63, 0) == air
    })
    .await;
    assert_eq!(ann.block_at(2, 63, 0), air);
    assert_eq!(ann.block_at(1, 63, 0), air);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sleeper_who_leaves_comes_back_beside_the_bed() {
    let saved = tempfile::tempdir().unwrap();
    let path = saved.path().join("world");
    let (instance, _dir, mut ann, mut bob) = at_night_in("red_bed", Some(&path)).await;
    nap(&mut ann, "sleep").await;
    assert_eq!(nap(&mut ann, "bed").await, "bed 2 63 0");
    drop(ann);
    let gone = |got: &[Other]| got.iter().any(|o| matches!(o, Other::Removed(_)));
    others_until(&mut bob, gone).await;

    let _ann = joined(&instance, "Ann").await;
    let came = |got: &[Other]| got.iter().any(|o| matches!(o, Other::Spawned { .. }));
    let got = others_until(&mut bob, came).await;
    let at = got.iter().find_map(|o| match o {
        Other::Spawned { position, .. } => Some(*position),
        _ => None,
    });
    let at = at.unwrap_or_else(|| panic!("Ann did not come back: {got:?}"));
    // Beside the bed, on the floor, not in it.
    assert!((at.1 - 63.0).abs() < 0.01, "{at:?}");
    assert!(at.2.abs() > 0.9 || at.0 < 1.0 || at.0 > 3.0, "{at:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_reads_and_clears_a_respawn_point() {
    hurry();
    let (instance, _dir, mut ann, _bob) = at_night("red_bed").await;
    assert_eq!(nap(&mut ann, "point").await, "point none");
    nap(&mut ann, "set").await;
    assert_eq!(
        nap(&mut ann, "point").await,
        "point orewyn:world 4 63 2 yaw 90 pitch 0 forced true"
    );

    ann.command("nap die").await.unwrap();
    let fought = fought_until(&mut ann, died).await;
    assert!(died(&fought), "{fought:?}");
    ann.respawn().await.unwrap();
    let got = seen_until(&mut ann, |_, got| teleported(got).is_some()).await;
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
    fought_until(ann, died).await;
    ann.respawn().await.unwrap();
    let turned = |s: &Seen| match s {
        Seen::Teleport { rotation, .. } => Some(*rotation),
        _ => None,
    };
    let got = seen_until(ann, |_, got| got.iter().any(|s| turned(s).is_some())).await;
    got.iter().rev().find_map(turned)
}

#[tokio::test]
async fn a_plugin_keeps_the_way_a_player_looks_at_the_respawn_point_over_a_restart() {
    const POINT: &str = "point orewyn:world 4 63 2 yaw 135 pitch 20 forced true";
    hurry();
    let saved = tempfile::tempdir().unwrap();
    let path = saved.path().join("world");
    let (instance, _dir, mut ann, bob) = at_night_in("red_bed", Some(&path)).await;
    ann.look(135.0, 20.0).await.unwrap();
    handled(&mut ann).await;
    nap(&mut ann, "here").await;
    assert_eq!(nap(&mut ann, "point").await, POINT);
    assert_eq!(die_and_look(&mut ann).await, Some((135.0, 20.0)));
    drop((ann, bob));
    instance.shutdown().await;

    let (instance, _dir, mut ann, _bob) = at_night_in("red_bed", Some(&path)).await;
    assert_eq!(nap(&mut ann, "point").await, POINT);
    assert_eq!(die_and_look(&mut ann).await, Some((135.0, 20.0)));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_the_dimension_and_the_clock_of_a_world() {
    let (instance, _dir, mut ann, _bob) = at_night("red_bed").await;
    assert_eq!(
        nap(&mut ann, "world").await,
        "world minecraft:overworld rate 1 paused false"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_asks_what_a_hand_may_change() {
    let lists = Lists::new("plugin-can-build");
    let dir = scene::add(plugins::package_of("orewyn_test_napper"));
    let keys = format!(
        "spawn-protection = 2\n{}{}",
        lists.toml(),
        world("survival", 0.5, None)
    );
    let config = plugins::config(&dir, &keys);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = stand(&instance, "Ann", 0.5).await;
    let mut bob = stand(&instance, "Bob", 1.5).await;
    // Ann is an operator, whom the spawn does not keep away.
    assert_eq!(nap(&mut ann, "may").await, "may yes yes no");
    assert_eq!(nap(&mut bob, "may").await, "may no yes no");
    instance.shutdown().await;
}
