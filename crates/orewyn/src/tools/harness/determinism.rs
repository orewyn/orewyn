//! Two runs of one scenario record the same, however late a busy machine makes the harness
//! (`cargo xtask extract-data` makes the data).

use std::time::Duration;

use crate::tools::harness::prelude::*;

fn pigs_on_a_run_that_lags(lag: Duration) -> Vec<Sighting> {
    let mut scenario = Scenario::new()
        .arena()
        .player("alice")
        .watch_entities("alice")
        // Two players: each logs in before the loop runs.
        .player("bob")
        .console(1, "summon minecraft:pig 4.5 64 0.5")
        .console(1, "summon minecraft:pig -4.5 64 0.5")
        .console(2, "summon minecraft:pig 0.5 64 4.5")
        .console(3, "summon minecraft:pig 0.5 64 -4.5")
        .steps(100);
    scenario.plan.lag = lag;
    let mut seen = Vec::new();
    scenario.assert(|view| seen = view.entities("alice"));
    seen
}

#[test]
fn a_vanilla_mob_walks_the_same_way_on_a_busy_machine() {
    let fast = pigs_on_a_run_that_lags(Duration::ZERO);
    let slow = pigs_on_a_run_that_lags(Duration::from_millis(700));
    assert!(!fast.is_empty());
    assert_eq!(fast, slow);
}

/// A rod that is cast in step 3 has a bobber from the same step, however late the harness is
/// with the cast.
#[test]
fn an_action_of_a_player_takes_effect_in_its_step_however_late() {
    let cast = |lag| {
        let mut scenario = Scenario::new()
            .arena()
            .player("alice")
            .watch_entities("alice")
            .console(1, "give alice minecraft:fishing_rod")
            .at(3, "alice", Action::UseItem(0.0, 0.0))
            .steps(8);
        scenario.plan.lag = lag;
        let mut first = None;
        scenario.assert(|view| {
            let seen = view.entities("alice");
            first = seen
                .iter()
                .find(|s| s.kind == "fishing_bobber")
                .map(|s| s.step);
        });
        first
    };
    let fast = cast(Duration::ZERO);
    assert_eq!(fast, Some(3));
    assert_eq!(cast(Duration::from_millis(700)), fast);
}
