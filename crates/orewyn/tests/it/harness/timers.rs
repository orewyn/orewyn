//! Timers (`host:schedule`, ADR i0506) through the harness.

use orewyn::tools::harness::prelude::*;

use super::common::package;

/// What each player hears: the tick after the join of each run of a timer.
const HEARD: [&str; 5] = ["beat 15", "beat 30", "once 30", "beat 45", "stop 50 true"];

/// At region scope the players' regions merge at step 10, while every timer is pending.
fn scenario() -> Scenario {
    Scenario::new()
        .package_under_test(package("orewyn_test_timers"))
        .player("alice")
        .player("bob")
        .steps(30)
}

#[test]
fn timers_run_on_their_tick_until_cancelled_at_every_scope() {
    scenario().at_every_declared_scope().assert(|view| {
        assert_eq!(view.messages("alice"), HEARD);
        assert_eq!(view.messages("bob"), HEARD);
    });
}

#[test]
fn timers_are_still_due_after_a_hot_reload() {
    scenario()
        .at_every_declared_scope()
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
