//! `host:rays` through the harness: a ray meets a block, or the player or the mob behind it
//! when the filter lets it pass
//! (`cargo xtask plugins` builds the plugins; `cargo xtask extract-data` makes the data).

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_ray_meets_the_glass_or_what_is_behind_it() {
    Scenario::new()
        .plugin(package("orewyn_test_flat"))
        .plugin(package("orewyn_test_rays"))
        .generator("test:flat")
        .physics()
        .player("alice")
        .player("bob")
        .operator("alice", 2)
        .steps(40)
        .at(5, "alice", Action::Command("build".into()))
        // Players join as spectators, which no ray hits.
        .at(6, "alice", Action::Command("gamemode survival bob".into()))
        .at(8, "bob", Action::MoveTo(8.5, 63.0, 4.5))
        .at(15, "alice", Action::Command("shoot".into()))
        .at(20, "alice", Action::Command("far 100000".into()))
        .assert(|view| {
            assert_eq!(
                view.messages("alice"),
                [
                    "Set bob's game mode to survival",
                    "0: minecraft:glass [4, 63, 4] West 4.00",
                    "1: player West 8.20",
                    "2: zombie #1 West 11.20",
                    // The ray ends above the slab: nothing.
                    "3: nothing",
                    "the rays of one call cross at most 65536 blocks",
                ]
            );
            assert_eq!(view.messages("bob"), ["you were hit"]);
        });
}
