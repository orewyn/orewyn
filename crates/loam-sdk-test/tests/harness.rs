//! The harness against the SDK-built example plugin `example:status`
//! (`cargo xtask plugins` builds it).

use std::path::PathBuf;

use loam_sdk_test::prelude::*;

fn status_package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/target/packages/loam_example_status.wasm")
}

fn scenario() -> Scenario {
    Scenario::new()
        .plugin(status_package())
        .player("alice")
        .steps(6)
        .status_at(2)
        .status_at(5)
}

#[test]
fn a_run_records_the_server_list_the_player_would_see() {
    let run = scenario().execute().unwrap_or_else(|e| panic!("{e}"));
    let statuses = run.log.of_kind("status");
    assert_eq!(statuses.len(), 2);
    assert!(statuses.iter().all(|s| !s.value.is_empty()));
}

#[test]
fn the_same_scenario_twice_gives_the_same_log() {
    let first = scenario().execute().unwrap_or_else(|e| panic!("{e}"));
    let second = scenario().execute().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(first.log.first_difference(&second.log), None);
}

#[test]
fn the_plugin_under_test_needs_cargo_loam_test() {
    if std::env::var_os("LOAM_PACKAGE").is_some() {
        return;
    }
    let Err(message) = Scenario::new().plugin_under_test().execute() else {
        panic!("a run without a package must fail");
    };
    assert!(message.contains("cargo loam test"), "{message}");
}
