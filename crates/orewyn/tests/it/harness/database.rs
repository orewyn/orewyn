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
