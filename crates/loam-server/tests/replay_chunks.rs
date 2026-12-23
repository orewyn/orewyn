//! A replay of a session that loads chunks answers as the session did
//! ([ADR 0402](../../../docs/adr/0402-replays-run-the-chunk-jobs-that-the-recording-counted.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::plugins::{self, Dir};
use loam_kernel::replay::{ReplayFile, read};
use loam_server::replay::run;
use loam_testclient::{LoginOutcome, TestClient};

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("loam-replay-{}-{name}", std::process::id()))
}

/// A flat world by a WebAssembly generator. The job share is 1 percent, so that the chunks of
/// one view take many ticks and which tick a chunk is ready in depends on the clock.
fn extra(recording: &Path, storage: &str) -> String {
    format!(
        "[replay]\nrecord = true\npath = {:?}\nfull-outputs = true\n\
         [worlds]\nview-distance = 4\njob-share = 1\n\
         [worlds.\"loam:world\"]\nspawn = [0.5, 64.0, 0.5]\ngenerator = \"example:flat\"\n\
         lighting = \"vanilla:lighting\"\n{storage}",
        recording.display().to_string()
    )
}

/// One player joins, waits for the view, walks into new chunks and waits for those.
async fn record(dir: &Dir, extra: &str, recording: &Path) -> ReplayFile {
    let instance = plugins::start(dir, extra).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let login = client.login("Ann", |_, _| {}).await.unwrap();
    assert!(matches!(login, LoginOutcome::Finished(_)));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    let wait = Duration::from_mins(1);
    assert!(client.wait_for_chunks(81, wait).await.unwrap());
    client.move_to(40.5, 64.0, 0.5).await.unwrap();
    assert!(client.wait_for_chunks(81, wait).await.unwrap());
    client
        .keep_alive_for(Duration::from_secs(1), true)
        .await
        .unwrap();
    drop(client);
    instance.shutdown().await;
    read(&std::fs::read(recording).unwrap()).unwrap()
}

fn assert_replays(dir: &Dir, extra: &str, file: &ReplayFile) {
    let chunk_ticks = file
        .ticks
        .iter()
        .filter(|t| t.outputs.iter().flatten().any(|l| l.starts_with("chunks ")))
        .count();
    assert!(chunk_ticks > 1, "the session loaded chunks over ticks");
    let config = plugins::config(dir, extra);
    for full in [false, true] {
        let outcome = run(&config, file, Vec::new(), full).unwrap();
        assert_eq!(outcome.divergence, None, "full = {full}");
        assert_eq!(outcome.ticks, file.ticks.len());
    }
}

#[tokio::test]
async fn a_session_that_generates_chunks_replays() {
    let dir = plugins::example_of("loam_example_flat");
    let recording = temp("generated.loamrpl");
    let extra = extra(&recording, "");
    let file = record(&dir, &extra, &recording).await;
    assert_replays(&dir, &extra, &file);
    let _ = std::fs::remove_file(recording);
}

#[tokio::test]
async fn a_replay_of_a_stored_world_writes_nothing_to_it() {
    let dir = plugins::example_of("loam_example_flat");
    let recording = temp("stored.loamrpl");
    let world = temp("stored-world");
    let storage = format!(
        "storage = \"vanilla:anvil\"\nseed = \"1\"\npath = {:?}\n",
        world.display().to_string()
    );
    let extra = extra(&recording, &storage);
    let file = record(&dir, &extra, &recording).await;
    // The folder as it was when the recording started: it did not exist.
    std::fs::remove_dir_all(&world).unwrap();
    assert_replays(&dir, &extra, &file);
    assert!(!world.exists(), "the replay wrote to the world folder");
    let _ = std::fs::remove_file(recording);
}
