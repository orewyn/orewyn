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
fn a_player_uses_the_villager_that_a_plugin_listens_to() {
    let packages =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/plugins/target/packages");
    Scenario::new()
        .plugin(packages.join("orewyn_test_flat.wasm"))
        .plugin(packages.join("orewyn_test_trades.wasm"))
        .generator("test:flat")
        .player("alice")
        .at(3, "alice", Action::UseEntity("villager".into()))
        .steps(8)
        .assert(|view| {
            // The plugin opens its trade screen when it hears `orewyn:player/interact-entity`.
            let screens = view.log().of_kind("screen");
            assert!(!screens.is_empty(), "{:?}", view.log());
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
