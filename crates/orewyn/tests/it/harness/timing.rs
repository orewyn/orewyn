//! A step is a fixed set of server ticks: what a player sees is filed under the step of the tick
//! that sent it, not under the step that the harness had reached when the client read it.

#![allow(clippy::panic, reason = "a failed test panics, also in a helper")]

use crate::harness::common;

use orewyn::tools::harness::prelude::*;

/// The `clock` player is told a count every tick.
fn counts_by_step() -> Vec<(u64, u64)> {
    let run = Scenario::new()
        .plugin(common::faults())
        .player("clock")
        .steps(20)
        .execute()
        .unwrap_or_else(|e| panic!("{e}"));
    let mut counts: Vec<(u64, u64)> = run
        .log
        .of_kind("message")
        .iter()
        .map(|o| {
            let n = o.value.strip_prefix("seen ").and_then(|n| n.parse().ok());
            (o.step, n.unwrap_or_else(|| panic!("{o}")))
        })
        .collect();
    counts.sort_unstable();
    counts
}

#[test]
fn every_step_holds_the_messages_of_its_own_three_ticks() {
    let counts = counts_by_step();
    let first = counts.first().map_or(0, |(_, n)| *n);
    // The last step also holds the ticks that the run waits for late effects.
    let before_last: Vec<(u64, u64)> = counts.into_iter().filter(|(step, _)| *step < 20).collect();
    let expected: Vec<(u64, u64)> = (0..57).map(|i| (i / 3 + 1, first + i)).collect();
    assert_eq!(before_last, expected);
}

#[test]
fn the_ticks_of_a_step_are_the_same_in_every_run() {
    assert_eq!(counts_by_step(), counts_by_step());
}
