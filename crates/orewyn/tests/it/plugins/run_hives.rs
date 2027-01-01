//! A plugin runs a hive with `vanilla:hives` off: it takes a bee in and lets it out with the
//! data it went in with (issue #2361).

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::building::{joined, providers, world};
use common::worlds::{no_others_for, seen_for_ticks};
use common::{logs, plugins};

fn gone(seen: &[Other], of: i32) -> bool {
    seen.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&of)))
}

/// The one bee that appears after `command`.
async fn bee_after(instance: &Instance, ann: &mut TestClient, command: &str) -> i32 {
    instance.command(command);
    next_bee(ann).await
}

/// The one bee that appears next.
async fn next_bee(ann: &mut TestClient) -> i32 {
    let seen = next(ann, |s| !spawned(s, "bee").is_empty()).await;
    spawned(&seen, "bee")[0]
}

/// Runs `command` once and waits until the bee `of` has left the world. The console runs
/// commands in order on the live state, so one run is enough.
async fn taken(instance: &Instance, ann: &mut TestClient, command: &str, of: i32) {
    instance.command(command);
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !gone(&seen, of) {
        assert!(clock::now() < deadline, "{of} stays: {:#?}", logs::lines());
        seen.extend(ann.others_in(Duration::from_millis(100)).await.unwrap());
    }
}

#[tokio::test]
async fn a_plugin_keeps_a_bee_and_lets_it_out_with_its_data() {
    logs::capture();
    let dir = scene::add(plugins::package_of("orewyn_test_hives")).toggle("vanilla:hives", false);
    let physics = "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator";
    let extra = world("survival", 0.5, None).replace("generator", physics);
    let config = plugins::config(&dir, &extra);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;

    // A bee whose time has passed stays in, as the core no longer lets it out.
    scene::block(
        &instance,
        [2, 63, 0],
        "beehive[facing=north]{bees:[{entity_data:{id:\"minecraft:bee\"},ticks_in_hive:600,min_ticks_in_hive:600}]}",
    );
    let bee = |o: &Other| !spawned(std::slice::from_ref(o), "bee").is_empty();
    no_others_for(&mut ann, 3_000, bee).await;
    let first = bee_after(&instance, &mut ann, "free").await;
    taken(&instance, &mut ann, "take @e[type=bee]", first).await;

    // What a bee went in with, it comes out with: the selector finds it again.
    let data = "{CustomName:\"Buzz\",NoAI:1b}";
    scene::summon(&instance, "bee", [4.5, 64.0, 4.5], data);
    let buzz = next_bee(&mut ann).await;
    // `summon` does not run the `Tags` of its data, so the command gives the tag.
    scene::tag(&instance, "@e[type=bee,name=Buzz]", "keeper");
    // The plugin's tag is there after its tick.
    seen_for_ticks(&instance, &mut ann, 2).await;
    let chosen = "take @e[type=bee,tag=keeper,name=Buzz]";
    taken(&instance, &mut ann, chosen, buzz).await;
    // The first bee is bee 0; let it out, then Buzz.
    bee_after(&instance, &mut ann, "free").await;
    let buzz = bee_after(&instance, &mut ann, "free").await;
    taken(&instance, &mut ann, chosen, buzz).await;
    instance.shutdown().await;
}
