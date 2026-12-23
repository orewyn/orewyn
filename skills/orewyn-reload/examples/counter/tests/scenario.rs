//! Run with `cargo orewyn test`, which builds the package first.

use orewyn_sdk_test::prelude::*;

/// A reload between two pings must not change what the player sees.
#[test]
fn the_count_survives_a_reload() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(8)
        .status_at(2)
        .status_at(6)
        .reload_at(4)
        .assert(|view| {
            let seen = view.statuses();
            assert!(seen[0].value.contains("Ping 1"), "{:?}", seen[0]);
            assert!(seen[1].value.contains("Ping 2"), "{:?}", seen[1]);
        });
}
