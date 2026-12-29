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
            // The answer to the join can still arrive after the first step: each
            // message counts this run alone.
            .assert(|view| {
                let said = view.messages("alice");
                assert!(
                    !said.is_empty() && said.iter().all(|m| *m == "visit 1"),
                    "{said:?}"
                );
            });
    }
}
