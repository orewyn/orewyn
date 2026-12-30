//! A plugin reads the extracted vanilla data, against the test plugin `test:vanilla-data`.

use orewyn::tools::harness::prelude::*;
use orewyn_shared::world::BlockRegistry;

use super::common::package;
use crate::common::vanilla;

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

#[test]
fn a_plugin_gets_the_block_registry_of_the_report() {
    let report = std::fs::read_to_string(vanilla::dir().join("reports/blocks.json"));
    let report = report.expect("run `cargo xtask extract-data`");
    let blocks = BlockRegistry::from_report(&report).expect("a block report");
    let states = blocks.state_count();
    let last = blocks.state_string(u32::try_from(states).unwrap() - 1);
    let said = format!("states={states} last={}", last.unwrap());
    Scenario::new()
        .arena()
        .package_under_test(package("orewyn_test_vanilla_data"))
        .player("alice")
        .steps(20)
        .at(2, "alice", Action::Command("vanilla registry".to_owned()))
        .assert(move |view| assert_eq!(view.messages("alice"), std::slice::from_ref(&said)));
}
