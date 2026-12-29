//! Each run of a scenario has a database of its own (orewyn/orewyn#862).

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_run_reads_no_rows_of_an_earlier_run() {
    // The test plugin keeps one row for each visit, and `/visits` counts them.
    for _ in 0..2 {
        Scenario::new()
            .plugin(package("orewyn_test_database"))
            .player("alice")
            .steps(20)
            .at(2, "alice", Action::Command("visits".into()))
            .assert(|view| assert_eq!(view.messages("alice"), ["visit 1"]));
    }
}

#[test]
fn a_slow_answer_is_seen_in_the_step_that_asked_for_it() {
    Scenario::new()
        .plugin(package("orewyn_test_database"))
        .player("alice")
        .steps(20)
        .at(2, "alice", Action::Command("count-far".into()))
        .assert(|view| {
            let answered = view.log().of_kind("message");
            let answer = answered.iter().find(|o| o.value == "visit 3000000");
            assert_eq!(answer.map(|o| o.step), Some(2), "{answered:?}");
        });
}
