//! The committed files under `bench/` are valid and agree with each other.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::PathBuf;

use orewyn::tools::bench::behaviour::Behaviour;
use orewyn::tools::bench::curves_file::Curves;
use orewyn::tools::bench::library::Library;
use orewyn::tools::bench::scenario::Scenario;
use orewyn::tools::bench::schedule::Schedule;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_scenario_and_behaviour_file_parses_and_round_trips() {
    let lib = Library::load(&root()).unwrap();
    assert!(lib.scenarios.len() >= 15 && lib.behaviours.len() >= 5);
    for s in lib.scenarios.values() {
        assert_eq!(
            *s,
            Scenario::parse(&toml::to_string(s).unwrap()).unwrap(),
            "{}",
            s.id
        );
    }
    for b in lib.behaviours.values() {
        assert_eq!(
            *b,
            Behaviour::parse(&toml::to_string(b).unwrap()).unwrap(),
            "{}",
            b.id
        );
    }
}

#[test]
fn every_scenario_has_expected_curves_and_a_schedule_at_every_size() {
    let lib = Library::load(&root()).unwrap();
    let curves = Curves::load(&root().join("bench/curves.toml")).unwrap();
    for (id, s) in &lib.scenarios {
        // A speedup scenario compares worker counts; it has no growth curve.
        assert!(
            s.speedup || curves.scenario.contains_key(id),
            "{id} has no entry in bench/curves.toml"
        );
        for size in s.sizes.iter().chain(&s.gate_sizes).chain(&[0]) {
            let schedule = Schedule::build(s, &lib.behaviours, *size).unwrap();
            assert!(schedule.plans.len() < 100_000, "{id} at {size}");
        }
    }
    for id in curves.scenario.keys() {
        assert!(
            lib.scenarios.contains_key(id),
            "bench/curves.toml names {id}, which has no file"
        );
    }
}

#[test]
fn the_benchmark_workflow_offers_every_scenario() {
    let lib = Library::load(&root()).unwrap();
    let workflow = root().join(".github/workflows/benchmark.yml");
    let workflow = std::fs::read_to_string(workflow).unwrap();
    // A scenario is the only list item there that is quoted.
    let offered: Vec<&str> = workflow
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- \"")?.strip_suffix('"'))
        .collect();
    let scenarios: Vec<&str> = lib.scenarios.keys().map(String::as_str).collect();
    assert_eq!(offered, scenarios);
}

#[test]
fn the_built_in_behaviours_are_the_files() {
    let lib = Library::load(&root()).unwrap();
    assert_eq!(orewyn::tools::bench::builtin::behaviours(), lib.behaviours);
}
