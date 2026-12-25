//! The harness against the SDK-built test plugin `test:status`
//! (`cargo xtask plugins` builds it).

use std::path::PathBuf;

use orewyn::tools::harness::prelude::*;

fn status_package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_status.wasm")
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
fn every_player_of_a_run_gets_into_the_world() {
    let run = scenario()
        .player("bob")
        .observe_block(2, "alice", 0, -64, 0)
        .observe_block(2, "bob", 0, -64, 0)
        .execute()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(run.log.of_kind("block").len(), 2);
}

#[test]
fn the_same_scenario_twice_gives_the_same_log() {
    let first = scenario().execute().unwrap_or_else(|e| panic!("{e}"));
    let second = scenario().execute().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(first.log.first_difference(&second.log), None);
}

#[test]
fn the_plugin_under_test_needs_cargo_orewyn_test() {
    if std::env::var_os("OREWYN_PACKAGE").is_some() {
        return;
    }
    let Err(message) = Scenario::new().plugin_under_test().execute() else {
        panic!("a run without a package must fail");
    };
    assert!(message.contains("cargo orewyn test"), "{message}");
}

fn flat_package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_flat.wasm")
}

#[test]
fn a_player_observes_the_blocks_that_a_generator_made() {
    Scenario::new()
        .plugin(flat_package())
        .generator("test:flat")
        .player("alice")
        .steps(8)
        .observe_block(2, "alice", 5, -64, 5)
        .observe_block(2, "alice", 5, 62, -3)
        .observe_block(3, "alice", 5, 63, 5)
        .observe_block(3, "alice", 4000, 0, 0)
        .assert(|view| {
            assert_eq!(
                view.blocks("alice"),
                [
                    "5,-64,5 minecraft:bedrock",
                    "5,62,-3 minecraft:stone",
                    // The log sorts a step's observations by text.
                    "4000,0,0 unloaded",
                    "5,63,5 minecraft:air",
                ]
            );
        });
}

fn harness_package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_harness.wasm")
}

#[test]
fn a_scenario_sets_the_client_the_operator_and_settings_and_confirms_setbacks() {
    Scenario::new()
        .plugin(harness_package())
        .player("alice")
        .client("alice", "fabric", &["meteor:hi", "wurst:x"])
        .operator("alice", 2)
        .setting("test:harness", "greeting", "welcome")
        .steps(14)
        .at(3, "alice", Action::MoveTo(9.5, 70.0, -2.5))
        .at(4, "alice", Action::ClickMenu(2))
        .assert(|view| {
            let messages = view.messages("alice");
            assert!(messages.contains(&"picked 2"), "{messages:?}");
            let client = "fabric [meteor:hi wurst:x] op 2 welcome";
            assert!(messages.contains(&client), "{messages:?}");
            // The move counts only when the setback was confirmed.
            assert!(messages.contains(&"x 9.5"), "{messages:?}");
        });
}

#[test]
fn a_kicked_player_is_an_observation_and_the_others_play_on() {
    Scenario::new()
        .plugin(harness_package())
        .player("alice")
        .player("bob")
        .steps(8)
        .at(2, "alice", Action::ClickMenu(8))
        .at(4, "alice", Action::ClickMenu(2))
        .at(4, "bob", Action::ClickMenu(2))
        .assert(|view| {
            let log = view.log();
            let kicks = log.of_kind("disconnected");
            assert_eq!(kicks.len(), 1, "{log:?}");
            assert_eq!(kicks[0].subject, "alice");
            assert_eq!(kicks[0].value, "you asked for it");
            assert!(!view.messages("alice").contains(&"picked 2"));
            assert!(view.messages("bob").contains(&"picked 2"));
        });
}
