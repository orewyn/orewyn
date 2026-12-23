//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn_sdk_test::prelude::*;

#[test]
fn warp_answers_and_send_needs_the_permission() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(8)
        .at(2, "alice", Action::Command("warp arena".into()))
        .at(4, "alice", Action::Command("warp send @a 1 2 3".into()))
        .assert(|view| {
            let said = view.messages("alice").join("\n");
            assert!(said.contains("Welcome to arena"), "{said}");
            assert!(said.contains("Incorrect argument"), "{said}");
        });
}
