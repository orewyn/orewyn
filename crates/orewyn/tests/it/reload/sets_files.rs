//! Reload sets that add and remove packages, toggle plugins and touch native
//! native plugins ([ADR-0061](../../../../docs/adr/ADR-0061-the-reload-trigger-and-reload-sets.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::natives::NativeGreeter;
use common::plugins::{self, pings, stage};
use common::reload;

use common::sets::*;

#[tokio::test]
async fn a_new_package_loads_without_a_restart_and_a_removed_one_unloads() {
    common::logs::capture();
    let dir = stage(&[]);
    let mut run = reload::start(dir, "").await;
    let id = "test:reload/added";
    run.dir.put(
        "9-added.wasm",
        "orewyn_test_reload_counter_v1",
        &[pings(id, &["motd"], &[], "")],
    );
    run.save_config();
    run.wait_for("v1 frame 1").await;
    run.dir.delete("9-added.wasm");
    run.wait_for("An orewyn server").await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_plugin_that_a_reload_adds_reads_its_folder_in_start() {
    common::logs::capture();
    let dir = stage(&[]).file("test:instance", "config.toml", "greeting = \"hello\"\n");
    let mut run = reload::start(dir, "").await;
    let manifest = "id = \"test:instance\"\nversion = \"1.0.0\"\n[permissions]\n\
         request = [\"host:instance/read\", \"host:schedule/timers\", \"host:settings/read\"]\n\
         [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";
    run.dir.put(
        "9-added.wasm",
        "orewyn_test_instance",
        &[manifest.to_owned()],
    );
    run.save_config();
    run.wait_for(";born with hello;").await;
    run.shutdown().await;
}

#[tokio::test]
async fn removing_a_provider_disables_its_hard_dependents_in_the_same_set() {
    let run = pair("1.0.0", "^1").await;
    let _player = join(&run).await;
    run.dir.delete(PROVIDER_FILE);
    run.wait_for_log(&["plugin removed", "test:wasm-greeter"])
        .await;
    run.wait_for_log(&["plugin removed", "test:consumer"]).await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_toggle_in_the_config_removes_a_plugin_and_turning_it_on_brings_back_its_state() {
    common::logs::capture();
    let id = "test:reload/toggle";
    let dir = stage(&[(
        "orewyn_test_reload_counter_v1",
        &[pings(id, &["motd"], &[], "")],
    )]);
    let mut run = reload::start(dir, "").await;
    for _ in 0..3 {
        run.motd().await;
    }
    run.dir = run.dir.toggle(id, false);
    run.save_config();
    // Wait in the log: a ping that reaches the plugin before it is off would count.
    run.wait_for_log(&["plugin removed", id]).await;
    assert!(run.motd().await.contains("An orewyn server"));
    run.dir = run.dir.toggle(id, true);
    run.save_config();
    run.wait_for("v1 frame 4").await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_toggle_of_a_native_foundation_is_not_applied_and_the_log_says_so() {
    common::logs::capture();
    let dir = stage(&[("orewyn_test_greeter_consumer", &[consumer(&requires("^1"))])]);
    let natives: Vec<Box<dyn orewyn::plugin::host::NativePlugin>> =
        vec![Box::new(NativeGreeter("test:native-greeter"))];
    let text = plugins::config_text(&dir, reload::FAST);
    let path = dir.path.join("orewyn.toml");
    std::fs::write(&path, &text).unwrap();
    let config = orewyn::config::Config::load(&path).unwrap();
    let instance = orewyn::instance::Instance::start_with(&config, natives)
        .await
        .unwrap();
    let off = text.replace(
        "[plugins]\n",
        "[plugins]\n\"test:native-greeter\" = false\n",
    );
    std::fs::write(&path, off).unwrap();
    for _ in 0..100 {
        if common::logs::has_line(&["native plugin", "test:native-greeter", "restart"]) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(common::logs::has_line(&[
        "native plugin",
        "test:native-greeter",
        "next start"
    ]));
    instance.shutdown().await;
}

#[tokio::test]
async fn one_failing_package_keeps_the_whole_set_from_applying() {
    common::logs::capture();
    let a = "test:reload/atomic-a";
    let b = "test:reload/atomic-b";
    let dir = stage(&[
        (
            "orewyn_test_reload_counter_v1",
            &[pings(a, &["motd"], &[], "")],
        ),
        (
            "orewyn_test_reload_plain_v1",
            &[pings(b, &["version-name"], &[], "")],
        ),
    ]);
    let mut run = reload::start(dir, "").await;
    run.dir.put(
        COUNTER_FILE,
        "orewyn_test_reload_counter_v2",
        &[pings(a, &["motd"], &[], "")],
    );
    run.dir.put(
        "1-orewyn_test_reload_plain_v1.wasm",
        "orewyn_test_reload_plain_v2",
        &[consumer("[requires]\n\"test:missing/api\" = \"^1\"\n").replace("test:consumer", b)],
    );
    run.wait_for_log(&["reload refused", "test:missing/api"])
        .await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        run.motd().await.contains("v1 frame"),
        "neither package changed"
    );
    run.shutdown().await;
}
