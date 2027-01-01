//! A scenario that reads a map as a player was sent it, against the test plugin `test:maps`.

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_scenario_reads_the_pixels_of_a_map_that_a_player_sees() {
    Scenario::new()
        .package_under_test(package("orewyn_test_maps"))
        .arena()
        .view_distance(3)
        .player("alice")
        .plugin(package("orewyn_test_scene"))
        .console(1, "scene give alice 1 minecraft:map")
        .at(3, "alice", Action::UseItem(0.0, 0.0))
        .at(10, "alice", Action::Command("paint 0 18".into()))
        .steps(16)
        .assert(|view| {
            let picture = view.map_colors("alice", 0);
            // The square that the plugin draws has its corner at 10, 20.
            assert_eq!(picture[20 * 128 + 10], 18, "{:?}", view.messages("alice"));
            assert_eq!(picture[0], 0);
        });
}
