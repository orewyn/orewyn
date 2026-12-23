//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn_sdk_test::prelude::*;

#[test]
fn the_motd_counts_server_list_requests() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(6)
        .status_at(2)
        .status_at(4)
        .assert(|view| {
            let motds = view.statuses();
            assert_eq!(motds.len(), 2);
            assert!(motds[0].value.contains("Ping 1"), "{:?}", motds[0]);
            assert!(motds[1].value.contains("Ping 2"), "{:?}", motds[1]);
        });
}

#[test]
fn the_plugin_gives_the_same_answers_in_every_scope_it_declares() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(6)
        .status_at(3)
        .at_every_declared_scope()
        .assert(|_| {});
}
