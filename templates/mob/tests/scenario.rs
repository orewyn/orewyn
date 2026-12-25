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

#[test]
fn a_worm_walks_around_a_wall_to_a_player_in_every_scope() {
    let player = [0.5, 64.0, 0.5];
    Scenario::new()
        .arena()
        .plugin_under_test()
        .player("alice")
        .watch_entities("alice")
        // The wall stands between the player and the worm.
        .console(1, "fill 4 64 -3 4 65 3 minecraft:stone")
        .console(2, "worm 8 64 0")
        // The time the worm has.
        .steps(80)
        .at_every_declared_scope()
        .assert(|view| {
            let way = view.entities("alice");
            assert!(
                view.reached("alice", "silverfish", player, 3.0).is_some(),
                "{way:?}"
            );
            let in_wall = way.iter().any(|s| {
                let [x, _, z] = s.at;
                (4.0..5.0).contains(&x) && (-3.0..4.0).contains(&z)
            });
            assert!(!in_wall, "{way:?}");
        });
}
