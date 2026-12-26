//! A recording that holds a reload replays to the same digests: the reload
//! set is an input of the tick that applied it
//! ([ADR-0067](../../../../docs/adr/ADR-0067-reload-in-replay.md)).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{pings, stage};
use common::reload;
use orewyn::instance::replay::run;
use orewyn::kernel::replay::read;

fn counter(id: &str) -> String {
    pings(id, &["motd"], &[], "")
}

#[tokio::test]
async fn a_recording_with_a_reload_replays_to_the_same_digests() {
    common::logs::capture();
    let id = "test:reload/replayed";
    let record = std::env::temp_dir().join(format!(
        "orewyn-test-{}-reload.orewynrpl",
        std::process::id()
    ));
    let dir = stage(&[("orewyn_test_reload_counter_v1", &[counter(id)])]);
    let table = format!(
        "[replay]\nrecord = true\npath = {:?}\nfull-outputs = true\n",
        record.display().to_string()
    );
    let mut running = reload::start(dir, &table).await;
    // The plugins as the recording starts with them.
    let start =
        std::env::temp_dir().join(format!("orewyn-test-{}-reload-start", std::process::id()));
    std::fs::create_dir_all(&start).unwrap();
    for entry in std::fs::read_dir(&running.dir.path).unwrap().flatten() {
        if entry.path().extension().is_some_and(|x| x == "wasm") {
            std::fs::copy(entry.path(), start.join(entry.file_name())).unwrap();
        }
    }
    let config_text = std::fs::read_to_string(running.dir.path.join("orewyn.toml")).unwrap();
    assert!(running.motd().await.contains("v1 frame 1"));
    running.dir.put(
        "0-orewyn_test_reload_counter_v1.wasm",
        "orewyn_test_reload_counter_v2",
        &[counter(id)],
    );
    running.wait_for("v2 frame").await;
    running.wait_for_log(&["reload applied", id]).await;
    let _ = running.motd().await;
    let live_dir = running.dir.path.display().to_string();
    running.shutdown().await;
    let file = read(&std::fs::read(&record).unwrap()).unwrap();
    assert!(
        file.ticks.iter().any(|t| !t.reload.is_empty()),
        "the recording holds the reload"
    );
    let text = config_text.replace(&live_dir, &start.display().to_string());
    let config = orewyn::config::Config::from_toml(&text).unwrap();
    let outcome = run(&config, &file, Vec::new(), true).unwrap();
    assert_eq!(outcome.divergence, None);
    assert_eq!(outcome.ticks, file.ticks.len());
    let _ = std::fs::remove_file(record);
    let _ = std::fs::remove_dir_all(start);
}
