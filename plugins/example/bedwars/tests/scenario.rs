//! A match as two players see it: run with `cargo orewyn test`.

use orewyn_sdk_test::prelude::*;

/// Alice is on Ember, at +x; Bob is on Tide, at -x. The match starts a second after they join.
fn match_of_two() -> Scenario {
    Scenario::new()
        .plugin_under_test()
        .generator("example:lanternfall")
        .setting("example:bedwars", "countdown-seconds", "1")
        .player("alice")
        .player("bob")
}

#[test]
fn the_map_is_in_the_package() {
    match_of_two()
        .steps(12)
        .observe_block(9, "alice", 0, 74, 0)
        .observe_block(9, "alice", 24, 65, 0)
        .assert(|view| {
            let seen = view.blocks("alice").join("; ");
            assert!(seen.contains("sea_lantern"), "{seen}");
            assert!(seen.contains("red_bed"), "{seen}");
        });
}

#[test]
fn iron_buys_wool_that_can_be_placed() {
    match_of_two()
        .steps(44)
        // Ember's forge gives iron; four buy sixteen wool at the shop.
        .at(12, "alice", Action::MoveTo(32.5, 65.0, 0.5))
        .at(34, "alice", Action::MoveTo(29.5, 65.0, 3.5))
        .at(35, "alice", Action::Use(29, 65, 4, Face::North))
        .at(37, "alice", Action::ClickMenu(11))
        .at(39, "alice", Action::CloseMenu)
        .at(40, "alice", Action::Use(27, 64, 3, Face::Up))
        .observe_block(43, "alice", 27, 65, 3)
        .assert(|view| {
            let seen = view.blocks("alice").join("; ");
            assert!(seen.contains("27,65,3 minecraft:red_wool"), "{seen}");
        });
}

#[test]
fn a_team_without_a_bed_is_out_at_its_next_fall() {
    match_of_two()
        .steps(40)
        .at(12, "bob", Action::MoveTo(22.5, 65.0, 0.5))
        .at(14, "bob", Action::StartDig(24, 65, 0))
        .at(17, "bob", Action::FinishDig(24, 65, 0))
        .observe_block(20, "bob", 24, 65, 0)
        // Alice falls off the world.
        .at(24, "alice", Action::MoveTo(28.5, 20.0, 0.5))
        .assert(|view| {
            let seen = view.blocks("bob").join("; ");
            assert!(seen.contains("24,65,0 minecraft:air"), "{seen}");
            let log = format!("{:?}", view.log().of_kind("title"));
            assert!(log.contains("Ember's bed is gone"), "{log}");
            assert!(log.contains("Tide wins"), "{log}");
        });
}

#[test]
fn swings_at_an_enemy_in_reach_wear_it_down() {
    match_of_two()
        .steps(34)
        // Bob stands two blocks west of Alice's spawn and looks east, at her.
        .at(12, "bob", Action::MoveTo(26.5, 65.0, 0.5))
        .at(13, "bob", Action::Look(-90.0, 0.0))
        .at(15, "bob", Action::Swing)
        .at(20, "bob", Action::Swing)
        .at(25, "bob", Action::Swing)
        .assert(|view| {
            let bars = view.log().of_kind("action-bar");
            let log = format!("{bars:?}");
            assert!(log.contains("Health 16"), "{log}");
            assert!(log.contains("Health 8"), "{log}");
        });
}
