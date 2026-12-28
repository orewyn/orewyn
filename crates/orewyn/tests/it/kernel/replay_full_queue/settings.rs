//! A changed setting that a client holds is sent again until its queue takes it.

use orewyn_kernel::EventSettings;
use orewyn_kernel::replay::Stepper;
use orewyn_model::model::{ManagementCall, PlayerCommand, Setting, WorldSet};

use super::{assert_replays, change_until_told, kernel, sends_the_origin, sent_again};
use crate::kernel::common::{join_rx, parts_full};

/// [`sent_again`] for a player of a world with chunks who has them, and replays it.
fn sent_again_with_chunks(setting: Setting, told: fn(&PlayerCommand) -> bool) {
    let (mut stepper, link) = kernel();
    let (_, mut queue) = join_rx(&link, "slow");
    let mut ticks = Vec::new();
    change_until_told(&mut stepper, &link, &mut ticks);
    assert!(sends_the_origin(&mut queue), "the chunk was never sent");
    ticks.extend(sent_again(
        &mut stepper,
        &link,
        &mut queue,
        || drop(link.manage(ManagementCall::SetSetting(setting))),
        told,
    ));
    assert_replays(&ticks);
}

/// [`sent_again`] for a player of a world without chunks.
fn sent_again_without_chunks(setting: Setting, told: fn(&PlayerCommand) -> bool) {
    let (parts, link) = parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    let mut stepper = Stepper::new(parts, true);
    let (_, mut queue) = join_rx(&link, "slow");
    sent_again(
        &mut stepper,
        &link,
        &mut queue,
        || drop(link.manage(ManagementCall::SetSetting(setting))),
        told,
    );
}

/// Whether the command sets the view distance that the setting was changed to.
fn is_new_view(command: &PlayerCommand) -> bool {
    matches!(command, PlayerCommand::ViewDistance(5))
}

/// Whether the command sets the simulation distance that the setting was changed to.
fn is_new_simulation(command: &PlayerCommand) -> bool {
    matches!(command, PlayerCommand::SimulationDistance(5))
}

#[test]
fn a_view_distance_that_did_not_fit_is_sent_again() {
    sent_again_with_chunks(Setting::ViewDistance(5), is_new_view);
}

#[test]
fn a_view_distance_is_sent_again_in_a_world_without_chunks() {
    sent_again_without_chunks(Setting::ViewDistance(5), is_new_view);
}

#[test]
fn a_simulation_distance_that_did_not_fit_is_sent_again() {
    sent_again_with_chunks(Setting::SimulationDistance(5), is_new_simulation);
}

#[test]
fn a_simulation_distance_is_sent_again_in_a_world_without_chunks() {
    sent_again_without_chunks(Setting::SimulationDistance(5), is_new_simulation);
}
