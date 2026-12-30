//! A recording that holds a reload replays to the same digests: the reload
//! set is an input of the tick that applied it
//! ([ADR-0067](../../../../docs/adr/ADR-0067-reload-in-replay.md)).

use crate::common;

use common::plugins::{self, pings, stage};
use common::reload::{self, Running};
use orewyn::instance::replay::run;
use orewyn::kernel::replay::read;

fn counter(id: &str) -> String {
    pings(id, &["motd"], &[], "")
}

/// Turns `raise-limits` of the plugin on or off, which starts a new copy of the same
/// package, and waits for that reload.
async fn raise(running: &mut Running, id: &str, on: bool) {
    let from = common::logs::lines().len();
    running.dir.extra.clear();
    if on {
        let lines = "raise-limits = true\n".to_owned();
        running.dir.extra.push((id.to_owned(), lines));
    }
    running.save_config();
    assert!(running.reload_applied(from, id).await, "rolled back");
}

/// A replay does not keep the package bytes of the start, so a set that starts a new copy of
/// an unchanged package reads it again, or takes it from the recording.
#[tokio::test]
async fn a_replay_starts_new_copies_of_packages_that_no_set_changes() {
    common::logs::capture();
    let id = "test:reload/unchanged";
    let record = std::env::temp_dir().join(format!(
        "orewyn-test-{}-unchanged.orewynrpl",
        std::process::id()
    ));
    let dir = stage(&[("orewyn_test_reload_counter_v1", &[counter(id)])]);
    let table = format!(
        "[replay]\nrecord = true\npath = {:?}\nfull-outputs = true\n",
        record.display().to_string()
    );
    let mut running = reload::start(dir, &table).await;
    let start = std::env::temp_dir().join(format!(
        "orewyn-test-{}-unchanged-start",
        std::process::id()
    ));
    common::replays::copy(&running.dir.path, &start).unwrap();
    let config_text = std::fs::read_to_string(running.dir.path.join("orewyn.toml")).unwrap();
    // The package of the start, which the replay reads from its directory.
    raise(&mut running, id, true).await;
    running.dir.put(
        "0-orewyn_test_reload_counter_v1.wasm",
        "orewyn_test_reload_counter_v2",
        &[counter(id)],
    );
    running.wait_for("v2 frame").await;
    // The package of the recording, which the directory of the replay does not hold.
    raise(&mut running, id, false).await;
    let _ = running.motd().await;
    let live_dir = running.dir.path.display().to_string();
    running.shutdown().await;
    let file = read(&std::fs::read(&record).unwrap()).unwrap();
    let sets: usize = file.ticks.iter().map(|t| t.reload.len()).sum();
    assert_eq!(sets, 3, "the recording holds each set");
    let text = config_text.replace(&live_dir, &start.display().to_string());
    let outcome = run(&plugins::parsed(&text), &file, Vec::new(), true).unwrap();
    assert_eq!(outcome.divergence, None);
    assert_eq!(outcome.ticks, file.ticks.len());
    let _ = std::fs::remove_file(record);
    let _ = std::fs::remove_dir_all(start);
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
    let config = plugins::parsed(&text);
    let outcome = run(&config, &file, Vec::new(), true).unwrap();
    assert_eq!(outcome.divergence, None);
    assert_eq!(outcome.ticks, file.ticks.len());
    let _ = std::fs::remove_file(record);
    let _ = std::fs::remove_dir_all(start);
}
