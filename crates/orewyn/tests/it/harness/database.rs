//! Each run of a scenario has a database of its own (orewyn/orewyn#862).

use std::path::PathBuf;

use orewyn::tools::harness::prelude::*;

fn database_package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_database.wasm")
}

#[test]
fn a_run_reads_no_rows_of_an_earlier_run() {
    // The test plugin keeps one row for each visit, and `/visits` counts them.
    for _ in 0..2 {
        Scenario::new()
            .plugin(database_package())
            .player("alice")
            .steps(20)
            .at(2, "alice", Action::Command("visits".into()))
            .assert(|view| assert_eq!(view.messages("alice"), ["visit 1"]));
    }
}
