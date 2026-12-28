//! `host:paths` through the harness: a plugin gets paths over the blocks of a world,
//! sees its own block writes, and is told `busy` when it asks for too much
//! (`cargo xtask plugins` builds the plugins; `cargo xtask extract-data` makes the data).

use orewyn::tools::harness::prelude::*;

use super::common::package;

fn scenario() -> Scenario {
    Scenario::new()
        .plugin(package("orewyn_test_flat"))
        .plugin(package("orewyn_test_paths"))
        .generator("test:flat")
        .player("alice")
}

#[test]
fn a_path_goes_around_a_wall_that_the_plugin_just_built() {
    scenario()
        .steps(30)
        .at(5, "alice", Action::Command("walk".into()))
        .at(10, "alice", Action::Command("wall".into()))
        .at(15, "alice", Action::Command("walk".into()))
        .assert(|view| {
            assert_eq!(
                view.messages("alice"),
                [
                    "reached true around false",
                    // Not the cached path of before the wall.
                    "reached true around true",
                    "reached true around true",
                ]
            );
        });
}

#[test]
fn a_plugin_that_asks_for_more_than_the_limit_is_busy() {
    scenario()
        .steps(60)
        .at(5, "alice", Action::Command("many 1025".into()))
        .assert(|view| assert_eq!(view.messages("alice"), ["busy 1025"]));
    scenario()
        .steps(60)
        .at(5, "alice", Action::Command("many 1024".into()))
        .assert(|view| assert_eq!(view.messages("alice"), ["answered 1024"]));
}
