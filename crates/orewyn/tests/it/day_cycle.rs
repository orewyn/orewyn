//! The day cycle of each world: a client sees it pass, `time` changes it and
//! a saved world keeps it (milestone 0.2.4).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use std::path::Path;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

/// The time of day after the client has listened for `ms` milliseconds.
async fn day_after(client: &mut TestClient, ms: u64) -> i64 {
    seen(client, ms).await;
    client.time().unwrap().1
}

#[tokio::test]
async fn the_day_passes_and_time_changes_it_for_one_world() {
    let instance = common::start(&format!("online-mode = false\n{TWO_WORLDS}")).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let first = day_after(&mut ann, 1200).await;
    let later = day_after(&mut ann, 1500).await;
    assert!(later > first, "{first} {later}");
    instance.command("time set night");
    let night = day_after(&mut ann, 400).await;
    assert!((13_000..13_200).contains(&night), "{night}");
    instance.command("time add 100");
    let after = day_after(&mut ann, 400).await;
    assert!(after >= night + 100, "{night} {after}");
    instance.shutdown().await;
}

async fn saved_world(world: &Path) -> Instance {
    common::start(&format!(
        "online-mode = false\n[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         storage = \"vanilla:anvil\"\npath = {:?}\n",
        world.display().to_string()
    ))
    .await
}

#[tokio::test]
async fn the_time_of_a_saved_world_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let instance = saved_world(dir.path()).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    instance.command("time set midnight");
    day_after(&mut ann, 400).await;
    drop(ann);
    instance.shutdown().await;
    let instance = saved_world(dir.path()).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let day = day_after(&mut ann, 1200).await;
    assert!((18_000..18_400).contains(&day), "{day}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_the_time_of_a_world() {
    for scope in SCOPES {
        let dir = only("test:commands", scope);
        let instance = plugins::start(&dir, TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        instance.command("time set 48000");
        // The console sets the default world, where Ann is.
        seen(&mut ann, 400).await;
        ann.command("clock").await.unwrap();
        assert_eq!(seen(&mut ann, 800).await, [message("day 2")], "{scope}");
        instance.shutdown().await;
    }
}
