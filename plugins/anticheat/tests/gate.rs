//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn_sdk_test::prelude::*;

/// The test players all log in from 127.0.0.1: three is the burst limit.
#[test]
fn three_players_from_one_address_all_get_in() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .player("bob")
        .player("carol")
        .steps(4)
        .assert(|view| {
            for name in ["alice", "bob", "carol"] {
                assert!(view.messages(name).is_empty(), "{name}");
            }
        });
}
