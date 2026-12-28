//! A plugin reads the extracted vanilla data, against the test plugin `test:vanilla-data`.

use orewyn::tools::harness::prelude::*;

use super::common::package;

#[test]
fn a_plugin_reads_the_vanilla_data_in_a_call_and_in_a_job() {
    let command = |what: &str| Action::Command(format!("vanilla {what}"));
    Scenario::new()
        .arena()
        .package_under_test(package("orewyn_test_vanilla_data"))
        .player("alice")
        .steps(40)
        .at(2, "alice", command("read"))
        .at(4, "alice", command("escape"))
        .at(6, "alice", command("job"))
        .assert(|view| {
            let said = "whole=true cobblestone=true listed=true structure_tag=true";
            assert_eq!(
                view.messages("alice"),
                [
                    said.to_owned(),
                    "`../NOTICE` is not a path inside the vanilla data".to_owned(),
                    format!("job: {said}"),
                ]
            );
        });
}

#[test]
fn a_plugin_reads_the_block_report_within_the_deadline_of_a_call() {
    Scenario::new()
        .arena()
        .package_under_test(package("orewyn_test_vanilla_data"))
        .player("alice")
        .steps(20)
        .at(2, "alice", Action::Command("vanilla report".to_owned()))
        .assert(|view| assert_eq!(view.messages("alice"), ["whole=true".to_owned()]));
}
