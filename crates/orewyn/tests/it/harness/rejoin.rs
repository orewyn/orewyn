//! A scenario whose players leave and join again, and whose instance restarts.

use orewyn::net::auth::offline_uuid;
use orewyn::tools::harness::prelude::*;

use super::common::package;

/// Alice stores a value on herself with the test plugin `test:keeper`.
fn keeper() -> Scenario {
    Scenario::new()
        .package_under_test(package("orewyn_test_keeper"))
        .player("alice")
        .at(2, "alice", keep("set"))
}

fn keep(what: &str) -> Action {
    Action::Command(format!("keep {what} {}", offline_uuid("alice")))
}

#[test]
fn a_player_leaves_and_joins_again_with_what_was_kept() {
    keeper()
        .keep_players()
        .at(4, "alice", Action::Leave)
        .at(5, "alice", keep("remove"))
        .at(6, "alice", Action::Join)
        .at(9, "alice", keep("read"))
        .steps(12)
        .assert(|view| {
            // A player who is gone does nothing, so the value was not removed.
            assert_eq!(
                view.messages("alice"),
                ["set", "welcome Some(7)", "read Some(7)"]
            );
        });
}

#[test]
fn a_player_joins_late_and_one_who_is_there_joins_again() {
    keeper()
        .keep_players()
        .at(3, "carol", Action::Join)
        .at(5, "alice", Action::Join)
        .steps(8)
        .assert(|view| {
            assert_eq!(view.messages("carol"), ["welcome None"]);
            assert_eq!(view.messages("alice"), ["set", "welcome Some(7)"]);
        });
}

#[test]
fn a_restart_keeps_the_worlds_and_the_players_and_they_join_again() {
    keeper()
        .arena()
        .plugin(package("orewyn_test_scene"))
        .console(
            2,
            "scene fill orewyn:world 2 64 2 2 64 2 minecraft:gold_block",
        )
        .restart_at(5)
        .observe_block(8, "alice", 2, 64, 2)
        .at(8, "alice", keep("read"))
        .steps(10)
        .assert(|view| {
            assert_eq!(view.blocks("alice"), ["2,64,2 minecraft:gold_block"]);
            assert_eq!(
                view.messages("alice"),
                ["set", "welcome Some(7)", "read Some(7)"]
            );
        });
}

#[test]
fn a_player_who_joins_acts_from_the_next_step() {
    let failed = keeper()
        .at(3, "alice", Action::Join)
        .at(3, "alice", keep("read"))
        .execute()
        .err()
        .unwrap_or_default();
    assert!(failed.contains("from the next step"), "{failed}");
}
