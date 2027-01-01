//! What a plugin changes of the attributes of a mob and a player is saved with it, and a mob
//! heeds its speed (ADR-2535).

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::building::{HOTBAR, item, joined, start_plugins};
use crate::common::clock::InGame;
use crate::common::mobs::removed;
use crate::common::plugins;
use crate::mobs_hurt::{config, next, spawned};

/// Runs `any <line>` until `ann` is told a line with `wanted`.
async fn told(instance: &Instance, ann: &mut TestClient, line: &str, wanted: &str) {
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        instance.command(&format!("any {line}"));
        let seen = ann.seen_in(Duration::from_millis(500)).await.unwrap();
        let messages: Vec<String> = seen
            .into_iter()
            .filter_map(|s| match s {
                Seen::Message(m) => Some(m),
                _ => None,
            })
            .collect();
        if messages.iter().any(|m| m.contains(wanted)) {
            return;
        }
        assert!(clock::now() < deadline, "{line}: {messages:#?}");
    }
}

/// The armour of 4 that `keep` adds is on each.
const COW: &str = "minecraft:cow 0.35 armor 4";
const PLAYER: &str = "minecraft:player 30 armor 4";

#[tokio::test]
async fn changed_attributes_are_kept_by_a_chunk_and_a_player_that_leave() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let world = tempfile::tempdir().unwrap();
    let config = config(Some(world.path())).replace(
        "view-distance = 2\n",
        "view-distance = 2\nunload-delay = 10\n",
    );
    let instance = start_plugins(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::summon(&instance, "cow", [3.5, 63.0, 0.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    instance.command("any keep @e[type=cow]");
    instance.command("any keep Ann");
    told(&instance, &mut ann, "kept @e[type=cow]", COW).await;
    told(&instance, &mut ann, "kept Ann", PLAYER).await;

    // The chunk of the cow unloads and loads again.
    scene::teleport(&instance, "Ann", [1000.5, 63.0, 0.5]);
    next(&mut ann, |s| removed(s, cow)).await;
    ann.others_in(Duration::from_secs(2)).await.unwrap();
    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    told(&instance, &mut ann, "kept @e[type=cow]", COW).await;

    // The player and the cow are saved by a stop and come back at the next start.
    instance.shutdown().await;
    let instance = start_plugins(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    told(&instance, &mut ann, "kept Ann", PLAYER).await;
    told(&instance, &mut ann, "kept @e[type=cow]", COW).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_heeds_the_movement_speed_that_a_plugin_sets() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::gamemode(&instance, "Ann", "creative");
    scene::summon(&instance, "cow", [8.5, 63.0, 0.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    instance.command("any root @e[type=cow]");
    ann.others_in(Duration::from_secs(1)).await.unwrap();
    ann.set_creative_slot(HOTBAR, item("wheat")).await.unwrap();

    // It would come for the wheat, and does not move from its place.
    let rooted = places(&mut ann, cow, Duration::from_secs(4), |_| false).await;
    let still = |&(x, _, z): &(f64, f64, f64)| (x - 8.5).hypot(z - 0.5) < 0.5;
    assert!(rooted.iter().all(still), "{rooted:?}");

    instance.command("any unroot @e[type=cow]");
    let near = |(x, _, z): (f64, f64, f64)| (x - 0.5).hypot(z - 0.5) < 3.0;
    let way = places(&mut ann, cow, Duration::from_secs(30), near).await;
    assert!(way.last().is_some_and(|&p| near(p)), "{way:?}");
    instance.shutdown().await;
}

/// Where `ann` is told the entity goes, until `done` says so or the time is up.
async fn places(
    ann: &mut TestClient,
    of: i32,
    time: Duration,
    done: impl Fn((f64, f64, f64)) -> bool,
) -> Vec<(f64, f64, f64)> {
    let deadline = clock::now() + time;
    let mut places = Vec::new();
    while clock::now() < deadline && !places.last().is_some_and(|&p| done(p)) {
        for seen in ann.others_in(Duration::from_millis(100)).await.unwrap() {
            if let Other::Moved { id, position, .. } = seen
                && id == of
            {
                places.push(position);
            }
        }
    }
    places
}
