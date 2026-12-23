//! Scenario tests: run with `cargo orewyn test`, which builds both packages first.

use orewyn_sdk_test::prelude::*;

/// The caller calls both contracts and shows the answers in the version text; the plugin
/// sets the MOTD. Both must be the same at every scope the plugin declares.
#[test]
fn both_contracts_answer_and_the_event_reaches_the_server_list() {
    Scenario::new()
        .plugin_under_test()
        .sibling("template-name-caller")
        .player("alice")
        .steps(8)
        .status_at(6)
        .at_every_declared_scope()
        .assert(|view| {
            let list = &view.statuses()[0].value;
            assert!(list.contains("Engine on, base speed 4"), "{list}");
            assert!(list.contains("speed 4, boosted 7, stand yes"), "{list}");
        });
}
