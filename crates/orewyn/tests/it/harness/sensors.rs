//! `host:sensors` through the harness: a plugin asks about all its mobs in one call and
//! gets for each what vanilla's sensors would see
//! (`cargo xtask plugins` builds the plugins; `cargo xtask extract-data` makes the data).

use std::path::PathBuf;

use orewyn::tools::harness::prelude::*;

fn package(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages")
        .join(format!("orewyn_test_{name}.wasm"))
}

fn scenario() -> Scenario {
    Scenario::new()
        .plugin(package("flat"))
        .plugin(package("sensors"))
        .generator("test:flat")
        .player("alice")
        .operator("alice", 2)
}

#[test]
fn each_mob_sees_what_is_in_range_from_the_nearest_and_not_through_a_wall() {
    scenario()
        .steps(50)
        .at(5, "alice", Action::Command("mobs".into()))
        .at(8, "alice", Action::Command("gamemode survival".into()))
        .at(15, "alice", Action::Command("look".into()))
        .at(25, "alice", Action::Command("gamemode creative".into()))
        .at(35, "alice", Action::Command("look".into()))
        .assert(|view| {
            let seen: Vec<_> = view
                .messages("alice")
                .into_iter()
                .filter(|m| m.starts_with(|c: char| c.is_ascii_digit()))
                .collect();
            assert_eq!(
                seen,
                [
                    // `!` is attackable, `?` is near and not seen: the third is behind a wall.
                    "1: players player! entities #4!,player!,#3?",
                    "2: players  entities ",
                    "3: players player? entities player?,#1?,#4?",
                    "9: no mob",
                    // A creative player is seen and left alone.
                    "1: players player entities #4!,player,#3?",
                    "2: players  entities ",
                    "3: players player? entities player?,#1?,#4?",
                    "9: no mob",
                ]
            );
        });
}

#[test]
fn a_dead_player_is_neither_seen_nor_attacked() {
    scenario()
        .player("bob")
        .steps(50)
        .at(5, "alice", Action::Command("mobs".into()))
        .at(8, "alice", Action::Command("gamemode survival".into()))
        .at(9, "alice", Action::Command("gamemode survival bob".into()))
        // Bob falls from high up and dies on the ground.
        .at(12, "bob", Action::MoveTo(0.5, 100.0, 0.5))
        .at(14, "bob", Action::MoveTo(0.5, 63.0, 0.5))
        .at(25, "alice", Action::Command("look".into()))
        .assert(|view| {
            let mob = view
                .messages("alice")
                .into_iter()
                .find(|m| m.starts_with("1:"));
            // Bob stays among the players, unseen, and is no living entity.
            assert_eq!(
                mob,
                Some("1: players player?,player! entities #4!,player!,#3?")
            );
        });
}

#[test]
fn a_plugin_that_asks_about_more_mobs_than_the_limit_is_busy() {
    scenario()
        .steps(30)
        .at(5, "alice", Action::Command("many 4097".into()))
        .assert(|view| {
            assert_eq!(view.messages("alice"), ["busy"]);
        });
    scenario()
        .steps(30)
        .at(5, "alice", Action::Command("many 4096".into()))
        .assert(|view| assert_eq!(view.messages("alice"), ["answered 4096"]));
}
