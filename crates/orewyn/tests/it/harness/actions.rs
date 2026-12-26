//! What a scripted player does with its hand, and a run with a part of vanilla off
//! (`cargo xtask extract-data` makes the data).

use orewyn::tools::harness::prelude::*;

#[test]
fn a_player_casts_the_rod_it_holds() {
    Scenario::new()
        .arena()
        .player("alice")
        .watch_entities("alice")
        .console(1, "give alice minecraft:fishing_rod")
        .at(3, "alice", Action::UseItem(0.0, 0.0))
        .steps(8)
        .assert(|view| {
            let seen = view.entities("alice");
            assert!(seen.iter().any(|s| s.kind == "fishing_bobber"), "{seen:?}");
        });
}

#[test]
fn a_part_of_vanilla_can_be_off() {
    Scenario::new()
        .without("vanilla:commands")
        .player("alice")
        .operator("alice", 2)
        .at(1, "alice", Action::Command("time query daytime".into()))
        .steps(4)
        .assert(|view| {
            let said = view.messages("alice");
            assert!(said.iter().any(|m| m.contains("Unknown")), "{said:?}");
        });
}
