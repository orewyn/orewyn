//! World and chunk events and the chunks that a plugin keeps (ADR-0368), on a saved world.

use crate::common::clock::count_ticks;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;

use crate::common;
use crate::forceload::{answers, ticks_at};
use common::building::{joined, providers, world};
use common::plugins::{config, package_of};
use common::{logs, reload};

/// The chunk that the plugin keeps, as it says it.
const KEPT: &str = "orewyn:world 62 62";

/// A saved stone world whose chunks leave soon, and a long deadline for plugin calls.
fn extra(dir: &Path) -> String {
    format!(
        "[plugin-limits]\nhard-deadline-ms = 24\n{}",
        world("creative", 0.5, Some(dir)).replace(
            "view-distance = 2\n",
            "view-distance = 2\nunload-delay = 20\n"
        )
    )
}

async fn heard(what: &str) {
    let line = format!("heard {what}");
    for _ in 0..600 {
        if logs::has_line(&[&line]) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the plugin never heard {what}: {:#?}", logs::lines());
}

fn times(what: &str) -> usize {
    let line = format!("heard {what}");
    logs::lines().iter().filter(|l| l.contains(&line)).count()
}

#[tokio::test]
async fn a_plugin_hears_worlds_and_chunks_load_and_go_once() {
    logs::capture();
    let saved = tempfile::tempdir().unwrap();
    let from = logs::lines().len();
    // Chunk 6 is in the player's region and outside its view, so that the instance hears it go.
    let settings = "arena = \"yes\"\nrelease-after = \"40\"\nchunk = \"6\"";
    let dir = package_of("orewyn_test_chunks").file("test:chunks", "config.toml", settings);
    let folder = saved.path().join("run");
    let mut config = config(&dir, &extra(&folder));
    config.plugin_limits.hard_deadline = common::plugins::HARD_DEADLINE;
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let client = joined(&instance, "alice").await;
    let near = "orewyn:world 6 6";
    let gone = format!("chunk-unloaded {near}");
    for _ in 0..600 {
        if logs::has_line_since(from, &[&gone]) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let new: Vec<String> = logs::lines().split_off(from);
    for what in [
        "loaded test:arena".to_owned(),
        "unloaded test:arena".to_owned(),
        format!("chunk-generated {near}"),
        format!("chunk-loaded {near}"),
        gone,
    ] {
        let line = format!("heard {what}");
        let count = new.iter().filter(|l| l.contains(&line)).count();
        assert_eq!(count, 1, "{what}: {new:#?}");
    }
    drop(client);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_kept_chunk_ticks_until_its_plugin_is_turned_off() {
    logs::capture();
    let saved = tempfile::tempdir().unwrap();
    let dir = package_of("orewyn_test_chunks");
    let mut running = reload::start_on(dir, &extra(saved.path()), "stone").await;
    let client = joined(&running.instance, "alice").await;
    heard(&format!("chunk-loaded {KEPT}")).await;
    answers(
        &running.instance,
        "gamerule random_tick_speed 4096",
        "is now set",
    )
    .await;
    ticks_at(&running.instance, 1000).await;
    assert_eq!(times(&format!("chunk-unloaded {KEPT}")), 0);

    running.dir = running.dir.clone().toggle("test:chunks", false);
    running.save_config();
    running.wait_for_log(&["plugin removed by a reload"]).await;
    // The chunk leaves `unload-delay` ticks later.
    tokio::time::sleep(Duration::from_secs(3)).await;
    answers(
        &running.instance,
        "setblock 1000 80 1000 stone",
        "That position is not loaded",
    )
    .await;
    drop(client);
    running.shutdown().await;
}

#[tokio::test]
async fn forced_chunks_of_a_plugin_are_those_of_forceload_and_saved() {
    logs::capture();
    let saved = tempfile::tempdir().unwrap();
    let dir = package_of("orewyn_test_chunks");
    // One command makes 300 host calls, which a short deadline cannot take on a slow runner.
    let extra = extra(saved.path()).replace("hard-deadline-ms = 24", "hard-deadline-ms = 250");
    let running = reload::start_on(dir.clone(), &extra, "stone").await;
    // More than the 256 that `keep-chunk` holds and that one `/forceload` takes.
    answers(&running.instance, "force 100 300", "heard forcing 300").await;
    answers(
        &running.instance,
        "forceload query",
        "300 force loaded chunks were found in orewyn:world at: [100, 0]",
    )
    .await;
    running.shutdown().await;

    let running = reload::start_on(dir, &extra, "stone").await;
    answers(
        &running.instance,
        "forceload query 6384 0",
        "Chunk at [399, 0] in orewyn:world is marked",
    )
    .await;
    answers(&running.instance, "forced", "heard 300 forced").await;
    answers(&running.instance, "unforce 100 300", "heard unforcing 300").await;
    answers(
        &running.instance,
        "forceload query",
        "No force loaded chunks were found",
    )
    .await;
    running.shutdown().await;
}
