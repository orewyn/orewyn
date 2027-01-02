//! A scripted player shoots a bow (`cargo xtask extract-data` makes the data).

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_player_shoots_the_bow_it_draws() {
    Scenario::new()
        .arena()
        .player("alice")
        .watch_entities("alice")
        .plugin(package("orewyn_test_scene"))
        .console(1, "scene give alice 1 minecraft:bow")
        .console(1, "scene give alice 1 minecraft:arrow")
        .at(3, "alice", Action::UseItem(0.0, 0.0))
        // More than the 20 ticks of a full draw later.
        .at(11, "alice", Action::ReleaseItem)
        .steps(14)
        .assert(|view| {
            let seen = view.entities("alice");
            let arrows: Vec<_> = seen.iter().filter(|s| s.kind == "arrow").collect();
            assert!(arrows.iter().all(|s| s.step >= 11), "{arrows:?}");
            assert!(!arrows.is_empty(), "{seen:?}");
        });
}
