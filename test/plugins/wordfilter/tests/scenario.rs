//! Scenario tests: run with `cargo orewyn test`, which builds the package first.

use orewyn::test::prelude::*;

#[test]
fn a_command_with_a_word_of_the_list_is_refused() {
    let command = |line: &str| Action::Command(line.to_owned());
    Scenario::new()
        .plugin_under_test()
        .player("alice")
        .steps(6)
        .at(2, "alice", command("greet a BadWord here"))
        .assert(|view| {
            let told = view.messages("alice");
            let refused = "That text has a word that is not allowed here.";
            assert!(told.contains(&refused), "{told:?}");
        });
}
