//! Scenario tests: run with `cargo loam test`, which builds the package first.

use loam_sdk_test::prelude::*;

/// The simulated players send the brand `vanilla` and no channels.
#[test]
fn a_vanilla_client_stays_in_every_declared_scope() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .player("bob")
        .steps(6)
        .at_every_declared_scope()
        .assert(|view| {
            assert!(view.log().of_kind("disconnected").is_empty());
            assert!(view.messages("alice").is_empty());
        });
}
