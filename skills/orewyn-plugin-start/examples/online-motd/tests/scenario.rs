//! Run with `cargo orewyn test`, which builds the package first.

use orewyn_sdk_test::prelude::*;

#[test]
fn the_motd_counts_the_players_online() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(6)
        .status_at(4)
        .assert(|view| {
            let motd = &view.statuses()[0].value;
            assert!(motd.contains("1 players online"), "{motd}");
        });
}
