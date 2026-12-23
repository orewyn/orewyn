//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn_sdk_test::prelude::*;

#[test]
fn a_player_is_welcomed_once_in_every_scope_the_plugin_declares() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .player("bob")
        .steps(20)
        .at_every_declared_scope()
        .assert(|view| {
            assert_eq!(view.messages("alice").len(), 1);
            assert_eq!(view.messages("bob").len(), 1);
        });
}
