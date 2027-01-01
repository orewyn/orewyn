//! A scenario gives a world its dimension type (issue #2225).

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_world_with_the_end_as_its_dimension_holds_no_block_above_256() {
    let scenario = Scenario::new()
        .dimension("orewyn:world", "minecraft:the_end")
        .physics()
        .player("alice")
        .plugin(package("orewyn_test_scene"))
        .console(1, "scene fill orewyn:world 0 300 0 0 300 0 minecraft:stone")
        .console(1, "scene fill orewyn:world 0 200 0 0 200 0 minecraft:stone")
        .observe_block(8, "alice", 0, 200, 0)
        .observe_block(8, "alice", 0, 300, 0)
        .steps(10);
    scenario.assert(|view| {
        let seen = view.blocks("alice");
        assert!(seen[0].contains("minecraft:stone"), "{seen:?}");
        assert!(!seen[1].contains("minecraft:stone"), "{seen:?}");
    });
}
