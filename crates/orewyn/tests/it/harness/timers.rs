//! Timers (`host:schedule`, ADR-0354) through the harness.

#![allow(clippy::panic, reason = "a failed test panics")]

use orewyn::tools::harness::prelude::*;

use super::common::package;
use crate::common::logs;

/// What each player hears: the tick after the join of each run of a timer.
const HEARD: [&str; 5] = ["beat 15", "beat 30", "once 30", "beat 45", "stop 50 true"];

fn scenario() -> Scenario {
    Scenario::new()
        .package_under_test(package("orewyn_test_timers"))
        .player("alice")
        .player("bob")
        .steps(30)
}

#[test]
fn timers_run_on_their_tick_until_cancelled() {
    scenario().assert(|view| {
        assert_eq!(view.messages("alice"), HEARD);
        assert_eq!(view.messages("bob"), HEARD);
    });
}

#[test]
fn a_handler_that_returns_an_error_reaches_the_log() {
    logs::capture();
    scenario().execute().unwrap_or_else(|e| panic!("{e}"));
    for said in [
        "the handler `greet` returned an error: nobody to greet",
        "the handler `due` returned an error: the last timer",
    ] {
        assert!(
            logs::has_line(&["test:timers", said]),
            "{said}: {:#?}",
            logs::lines()
        );
    }
}

#[test]
fn timers_are_still_due_after_a_hot_reload() {
    scenario()
        .reload_at(4)
        .assert(|view| assert_eq!(view.messages("alice"), HEARD));
}

#[test]
fn a_copy_with_nothing_due_is_not_called() {
    Scenario::new()
        .plugin(package("orewyn_test_timers_idle"))
        .player("alice")
        .steps(12)
        // One call: the join. The call of the timer counts itself at its end.
        .assert(|view| assert_eq!(view.messages("alice"), ["calls before 1"]));
}

#[test]
fn a_tick_system_runs_every_tick_without_a_query() {
    Scenario::new()
        .plugin(package("orewyn_test_ticker"))
        .player("alice")
        .steps(12)
        .assert(|view| assert_eq!(view.messages("alice"), ["ticked"]));
}
