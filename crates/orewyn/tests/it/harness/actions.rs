//! What a scripted player does with its hand, and a run with a part of vanilla off
//! (`cargo xtask extract-data` makes the data).

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_player_casts_the_rod_it_holds() {
    Scenario::new()
        .arena()
        .player("alice")
        .watch_entities("alice")
        .plugin(package("orewyn_test_scene"))
        .console(1, "scene give alice 1 minecraft:fishing_rod")
        .at(3, "alice", Action::UseItem(0.0, 0.0))
        .steps(8)
        .assert(|view| {
            let seen = view.entities("alice");
            assert!(seen.iter().any(|s| s.kind == "fishing_bobber"), "{seen:?}");
        });
}

#[test]
fn a_player_uses_the_villager_that_a_plugin_listens_to() {
    Scenario::new()
        .plugin(package("orewyn_test_flat"))
        .plugin(package("orewyn_test_trades"))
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
fn a_player_clicks_the_trade_screen() {
    let packages =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/plugins/target/packages");
    Scenario::new()
        .plugin(packages.join("orewyn_test_flat.wasm"))
        .plugin(packages.join("orewyn_test_trades.wasm"))
        .generator("test:flat")
        .player("alice")
        .plugin(package("orewyn_test_scene"))
        .console(1, "scene give alice 4 minecraft:wheat")
        .at(3, "alice", Action::UseEntity("villager".into()))
        // The wheat from the hotbar into the first payment slot, then the result.
        .at(7, "alice", Action::ClickMenu(30))
        .at(8, "alice", Action::ClickMenu(0))
        .at(9, "alice", Action::ClickMenu(2))
        .steps(14)
        .assert(|view| {
            let said = view.messages("alice");
            assert!(
                said.iter().any(|m| m.contains("trade 1 0 1")),
                "{:?}",
                view.log()
            );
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

#[test]
fn a_player_starts_and_stops_to_sprint() {
    Scenario::new()
        .plugin(package("orewyn_test_harness"))
        .player("alice")
        .at(1, "alice", Action::Sprint(true))
        .at(3, "alice", Action::Sprint(false))
        .steps(6)
        .assert(|view| {
            let said = view.messages("alice");
            let sprints: Vec<_> = said.iter().filter(|m| m.starts_with("sprint ")).collect();
            assert_eq!(sprints, [&"sprint true", &"sprint false"]);
        });
}

#[test]
fn a_sneaking_player_passes_a_claimed_block_by() {
    let click = Action::Use(2, 64, 0, Face::Up);
    Scenario::new()
        .arena()
        .plugin(package("orewyn_test_portals"))
        .plugin(package("orewyn_test_scene"))
        .player("alice")
        .console(
            1,
            "scene fill orewyn:world 2 64 0 2 64 0 minecraft:crafting_table",
        )
        .console(1, "scene give alice 1 minecraft:stick")
        .at(3, "alice", click.clone())
        .at(4, "alice", Action::Sneak(true))
        .at(5, "alice", click.clone())
        .at(6, "alice", Action::Sneak(false))
        .at(7, "alice", click)
        .steps(10)
        .assert(|view| {
            let said = view.messages("alice");
            let used = "used with the main hand";
            let sneaked = "item on minecraft:crafting_table, sneaking true";
            assert_eq!(said, [used, sneaked, used]);
        });
}

/// Whether `alice` saw its open screen say this number.
fn screen_said(view: &View, number: &str) -> bool {
    view.log()
        .of_kind("screen-data")
        .iter()
        .any(|o| o.subject == "alice" && o.value == number)
}

#[test]
fn a_player_takes_an_offer_of_an_enchanting_table() {
    Scenario::new()
        .arena()
        .player("alice")
        .plugin(package("orewyn_test_stations"))
        .plugin(package("orewyn_test_scene"))
        .console(
            1,
            "scene fill orewyn:world 2 64 0 2 64 0 minecraft:enchanting_table",
        )
        // A creative player needs no levels.
        .console(1, "scene gamemode alice creative")
        .console(1, "scene give alice 1 minecraft:stick")
        .console(1, "scene give alice 5 minecraft:lapis_lazuli")
        .at(3, "alice", Action::Use(2, 64, 0, Face::Up))
        // The stick and the lapis lazuli from the hotbar into the table.
        .at(5, "alice", Action::ClickMenu(29))
        .at(6, "alice", Action::ClickMenu(0))
        .at(7, "alice", Action::ClickMenu(30))
        .at(8, "alice", Action::ClickMenu(1))
        .at(10, "alice", Action::ClickButton(0))
        .steps(14)
        .assert(|view| {
            // The first offer has a cost until it is taken. An enchanted item gets none.
            let offers = view.log().of_kind("screen-data");
            let taken = offers.iter().any(|o| o.step >= 10 && o.value == "0 0");
            assert!(screen_said(view, "0 1") && taken, "{:?}", view.log());
        });
}

#[test]
fn a_player_chooses_the_power_of_a_beacon() {
    Scenario::new()
        .arena()
        .player("alice")
        .plugin(package("orewyn_test_scene"))
        .console(
            1,
            "scene fill orewyn:world 1 63 -1 3 63 1 minecraft:iron_block",
        )
        .plugin(package("orewyn_test_stations"))
        .console(1, "scene fill orewyn:world 2 64 0 2 64 0 minecraft:beacon")
        .console(1, "scene give alice 1 minecraft:iron_ingot")
        // A beacon looks at its pyramid every 80 ticks.
        .at(32, "alice", Action::Use(2, 64, 0, Face::Up))
        .at(34, "alice", Action::ClickMenu(28))
        .at(35, "alice", Action::ClickMenu(0))
        .at(37, "alice", Action::SetBeacon("speed".into(), None))
        .steps(42)
        .assert(|view| {
            // One layer, and then speed, the first effect of the registry, as its ID plus one.
            assert!(screen_said(view, "0 1"), "{:?}", view.log());
            assert!(screen_said(view, "1 1"), "{:?}", view.log());
        });
}
