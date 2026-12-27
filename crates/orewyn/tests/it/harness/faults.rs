//! The harness catches the faults that a plugin can have. One plugin has them all
//! (`test/plugins/harness-faults`); the name of the player picks the fault.

#![allow(clippy::panic, reason = "a failed test panics, also in a helper")]

use crate::harness::common;

use orewyn::tools::harness::prelude::*;

fn scenario(players: &[&str]) -> Scenario {
    players.iter().fold(
        Scenario::new()
            .package_under_test(common::faults())
            .steps(18),
        |s, p| s.player(p),
    )
}

/// The failure text of a scenario that must fail.
fn failure(s: Scenario) -> String {
    match s.execute() {
        Ok(run) => panic!("the scenario passed: {:?}", run.log),
        Err(message) => message,
    }
}

#[test]
fn reload_at_passes_when_restore_keeps_the_state() {
    let run = scenario(&["alice"]).reload_at(9).execute();
    let log = run.unwrap_or_else(|e| panic!("{e}")).log;
    // The count runs on past the reload: 18 steps are at least 54 ticks.
    assert!(log.messages("alice").contains(&"seen 50"), "{log:?}");
}

#[test]
fn a_restore_hook_that_drops_state_fails_the_reload_check() {
    let message = failure(scenario(&["forgetful"]).reload_at(9));
    assert!(message.contains("the reload changed"), "{message}");
    assert!(message.contains("#[orewyn::restore]"), "{message}");
}

#[test]
fn a_restore_hook_that_fails_fails_the_reload_check() {
    let message = failure(scenario(&["refuser"]).reload_at(9));
    assert!(message.contains("rolled back"), "{message}");
    assert!(message.contains("this restore always fails"), "{message}");
}

// The hooks of a large package take longer together than the tick that an instance allows.
#[test]
fn a_reload_that_takes_longer_than_a_tick_does_not_fail_a_test() {
    let run = scenario(&["slow"]).reload_at(9).execute();
    run.unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_reload_outside_the_run_fails() {
    let message = failure(scenario(&["alice"]).reload_at(19));
    assert!(message.contains("outside the 18 steps"), "{message}");
}

#[test]
fn a_looping_plugin_reports_its_trap() {
    let message = failure(scenario(&["looper"]));
    assert!(
        message.contains("test:harness-faults was paused during the run"),
        "{message}"
    );
    assert!(message.contains("3 traps"), "{message}");
    assert!(message.contains("the hard deadline passed"), "{message}");
}

#[test]
fn a_single_trap_fails_the_run_with_the_hosts_reason() {
    let spin = Action::Command("spin".into());
    let message = failure(scenario(&["alice"]).at(3, "alice", spin));
    assert!(
        message.contains("test:harness-faults trapped during the run"),
        "{message}"
    );
    assert!(message.contains("the hard deadline passed"), "{message}");
}

// `test:jobs` logs how a job ends and goes on, as a plugin that ignores the error does.
#[test]
fn a_job_that_traps_fails_the_run_with_the_hosts_reason() {
    let crunch = Action::Command("crunch memory".into());
    // The job runs beside the tick, so the run goes on long enough for it to end.
    let jobs = Scenario::new()
        .package_under_test(common::package("orewyn_test_jobs"))
        .player("alice")
        .steps(60)
        .at(3, "alice", crunch);
    let message = failure(jobs);
    assert!(
        message.contains("test:jobs trapped during the run"),
        "{message}"
    );
}
