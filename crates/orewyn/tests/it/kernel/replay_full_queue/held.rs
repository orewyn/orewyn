//! Whatever else a client holds is sent again until its queue takes it.

use std::sync::Arc;

use orewyn_kernel::replay::Stepper;
use orewyn_kernel::{CommandEnv, PlayerSettings};
use orewyn_model::model::{
    CombatCommand, Difficulty, EdgeLink, GameMode, PlayerCommand, Setting, WeatherShown,
};

use super::{
    assert_replays_on, change_until_told, kernel_of, kernel_with, sends_the_origin, sent_again,
};
use crate::kernel::combat_data::combat_data as data;
use crate::kernel::common::join_rx;

/// Runs `line` while the queue of the player `slow` is full: what `told` matches comes once
/// the queue has room, and the recording replays.
pub(super) fn held(line: &str, told: fn(&PlayerCommand) -> bool) {
    held_in(&PlayerSettings::default(), line, told);
}

/// [`held`] with these settings of players.
fn held_in(players: &PlayerSettings, line: &str, told: fn(&PlayerCommand) -> bool) {
    held_on(|| kernel_with(players.clone()), line, told);
}

/// [`held`] on the kernels that `build` makes.
fn held_on(build: impl Fn() -> (Stepper, EdgeLink), line: &str, told: fn(&PlayerCommand) -> bool) {
    let (mut stepper, edge) = build();
    let (_, mut queue) = join_rx(&edge, "slow");
    let mut ticks = Vec::new();
    change_until_told(&mut stepper, &edge, &mut ticks);
    assert!(sends_the_origin(&mut queue), "the chunk was never sent");
    let change = || edge.console(line.to_owned());
    ticks.extend(sent_again(&mut stepper, &edge, &mut queue, change, told));
    assert_replays_on(build(), &ticks);
}

#[test]
fn a_difficulty_that_did_not_fit_is_sent_again() {
    held("difficulty hard", |c| {
        matches!(c, PlayerCommand::Difficulty(Difficulty::Hard))
    });
}

#[test]
fn a_game_mode_that_did_not_fit_is_sent_again() {
    held("gamemode creative slow", |c| {
        matches!(c, PlayerCommand::GameMode(GameMode::Creative, _))
    });
}

/// An operator of level 1 who holds the game master blocks is told level 2, and so again
/// when that did not fit.
#[test]
fn an_operator_level_that_did_not_fit_is_sent_again() {
    let admin = |env: &mut CommandEnv| {
        let blocks = "orewyn:game-master-blocks".to_owned();
        env.permissions.insert(blocks, 1);
        env.access
            .live()
            .set(Setting::OperatorUserPermissionLevel(1));
    };
    let build = || kernel_of(PlayerSettings::default(), admin);
    held_on(build, "op slow", |c| {
        matches!(c, PlayerCommand::OperatorLevel(2))
    });
}

#[test]
fn a_command_tree_that_did_not_fit_is_sent_again() {
    held("op slow", |c| matches!(c, PlayerCommand::CommandTree(_)));
}

#[test]
fn reduced_debug_info_that_did_not_fit_is_sent_again() {
    held("gamerule reduced_debug_info true", |c| {
        matches!(c, PlayerCommand::ReducedDebugInfo(true))
    });
}

#[test]
fn limited_crafting_that_did_not_fit_is_sent_again() {
    held("gamerule limited_crafting true", |c| {
        matches!(c, PlayerCommand::LimitedCrafting(true))
    });
}

#[test]
fn a_world_border_that_did_not_fit_is_sent_again() {
    held("worldborder set 100", |c| {
        matches!(c, PlayerCommand::Border(_))
    });
}

#[test]
fn a_start_of_rain_that_did_not_fit_is_sent_again() {
    held("weather rain", |c| {
        matches!(c, PlayerCommand::Weather(WeatherShown::Raining(true)))
    });
}

#[test]
fn health_that_did_not_fit_is_sent_again() {
    // Nobody is hurt without the damage types of the data.
    let players = PlayerSettings {
        combat: Some(Arc::new(data().clone())),
        ..PlayerSettings::default()
    };
    held_in(&players, "effect give slow instant_damage 1 1", |c| {
        matches!(
            c,
            PlayerCommand::Combat(CombatCommand::Health { health, .. }) if *health < 20.0
        )
    });
}
