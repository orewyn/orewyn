//! A scenario that keeps its players, against the test plugin `test:keeper`.

use std::path::PathBuf;

use orewyn::net::auth::offline_uuid;
use orewyn::tools::harness::prelude::*;

/// Alice asks what is stored on her, stores it, asks again, removes it and asks again.
fn visits() -> Scenario {
    let package = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_keeper.wasm");
    let uuid = offline_uuid("alice");
    let asks = ["read", "set", "read", "read", "remove", "read"];
    let mut scenario = Scenario::new()
        .package_under_test(package)
        .player("alice")
        .steps(14);
    for (step, what) in (2..).step_by(2).zip(asks) {
        let command = Action::Command(format!("keep {what} {uuid}"));
        scenario = scenario.at(step, "alice", command);
    }
    scenario
}

#[test]
fn a_scenario_keeps_its_players_across_a_reload_and_each_run_starts_without_them() {
    visits()
        .keep_players()
        // Between `set` and the reads that follow.
        .reload_at(7)
        .at_every_declared_scope()
        .assert(|view| {
            assert_eq!(
                view.messages("alice"),
                [
                    "read None",
                    "set",
                    "read Some(7)",
                    "read Some(7)",
                    "remove",
                    "read None",
                ]
            );
        });
}

#[test]
fn a_scenario_that_does_not_ask_keeps_no_players() {
    visits().assert(|view| {
        assert_eq!(view.messages("alice"), ["players are not kept"; 6]);
    });
}
