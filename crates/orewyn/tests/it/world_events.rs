//! World and chunk events and the chunks that a plugin keeps (ADR i0521), on a saved world.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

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

/// Writes the settings of the plugin, in its folder of the plugin directory.
fn settings(dir: &common::plugins::Dir, text: &str) {
    let id: orewyn::plugin::PluginId = "test:chunks".parse().unwrap();
    let folder = dir.path.join(id.folder());
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("config.toml"), text).unwrap();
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
    let dir = package_of("orewyn_test_chunks")
        .set("test:chunks", "worlds = [\"orewyn:world\", \"test:*\"]");
    // Chunk 6 is in the player's region and outside its view, so that the instance hears it go.
    settings(
        &dir,
        "arena = \"yes\"\nrelease-after = \"40\"\nchunk = \"6\"",
    );
    let folder = saved.path().join("run");
    let mut config = config(&dir, &extra(&folder));
    config.plugin_limits.hard_deadline = common::plugins::HARD_DEADLINE;
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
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
