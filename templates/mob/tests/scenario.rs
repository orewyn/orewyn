//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn::test::prelude::*;

#[test]
fn a_worm_smells_a_near_player_and_leaves_when_nobody_is_near_in_every_scope() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .operator("alice", 2)
        .steps(30)
        .at(2, "alice", Action::Command("gamemode creative".into()))
        .at(5, "alice", Action::Command("worm 3 64 0".into()))
        .at(15, "alice", Action::Command("worm 300 64 0".into()))
        .at_every_declared_scope()
        .assert(|view| {
            let worm: Vec<_> = view
                .messages("alice")
                .into_iter()
                .filter(|m| m.starts_with("The worm"))
                .collect();
            assert_eq!(
                worm,
                ["The worm smells a player.", "The worm burrows away."]
            );
        });
}
