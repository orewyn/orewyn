//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn::test::prelude::*;

#[test]
fn a_command_makes_a_pig() {
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(20)
        .at(5, "alice", Action::Command("pig 3 64 0".into()))
        .assert(|view| assert_eq!(view.messages("alice"), ["A pig."]));
}
