//! Two runs of one scenario record the same, however late a busy machine makes the harness
//! (`cargo xtask extract-data` makes the data).

use std::path::PathBuf;
use std::time::Duration;

use crate::tools::harness::prelude::*;

/// The scene plugin, which arranges what a run starts from.
fn scene() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_scene.wasm")
}

fn pigs_on_a_run_that_lags(lag: Duration) -> Vec<Sighting> {
    let mut scenario = Scenario::new()
        .arena()
        .player("alice")
        .watch_entities("alice")
        // Two players: each logs in before the loop runs.
        .player("bob")
        .plugin(scene())
        .console(1, "scene summon orewyn:world minecraft:pig 4.5 64 0.5")
        .console(1, "scene summon orewyn:world minecraft:pig -4.5 64 0.5")
        .console(2, "scene summon orewyn:world minecraft:pig 0.5 64 4.5")
        .console(3, "scene summon orewyn:world minecraft:pig 0.5 64 -4.5")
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
            .plugin(scene())
            .console(1, "scene give alice 1 minecraft:fishing_rod")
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

/// `test:causes` changes a block on two ticks in a row. With steps of one tick the log has
/// each state under its own tick, however late the harness is.
#[test]
fn every_tick_has_its_own_look_however_late() {
    let package = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_causes.wasm");
    let blink = |lag| {
        let mut scenario = Scenario::new()
            .every_tick()
            .arena()
            .package_under_test(&package)
            .player("alice")
            .console(2, "blink")
            .observe_block(2, "alice", 2, 64, 2)
            .observe_block(3, "alice", 2, 64, 2)
            .observe_block(4, "alice", 2, 64, 2)
            .steps(5);
        scenario.plan.lag = lag;
        let mut seen = Vec::new();
        scenario.assert(|view| {
            let blocks = view.log().of_kind("block").into_iter();
            seen = blocks.map(|o| (o.step, o.value.clone())).collect();
        });
        seen
    };
    let fast = blink(Duration::ZERO);
    let at = |step, block: &str| (step, format!("2,64,2 minecraft:{block}"));
    assert_eq!(
        fast,
        [at(2, "air"), at(3, "gold_block"), at(4, "diamond_block")]
    );
    assert_eq!(blink(Duration::from_millis(700)), fast);
}
