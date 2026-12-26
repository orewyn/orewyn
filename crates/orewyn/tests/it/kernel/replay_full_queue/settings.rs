//! A changed setting that a client holds is sent again until its queue takes it.

use orewyn::kernel::EventSettings;
use orewyn::kernel::replay::{Stepper, TickRecord};
use orewyn::model::{EdgeLink, ManagementCall, PlayerCommand, Setting, WorldSet};
use tokio::sync::mpsc::Receiver;

use super::{MORE_THAN_QUEUE, assert_replays, change_until_told, drain, kernel, sends_the_origin};
use crate::kernel::common::{join_rx, parts_full};

/// Fills the queue, changes the setting while it is full, then reads: the command that `told`
/// matches comes in the next tick, before any chunk, and only once. Returns the ticks.
fn sent_again(
    stepper: &mut Stepper,
    link: &EdgeLink,
    queue: &mut Receiver<PlayerCommand>,
    setting: Setting,
    told: fn(&PlayerCommand) -> bool,
) -> Vec<TickRecord> {
    let mut ticks = Vec::new();
    for message in 0..MORE_THAN_QUEUE {
        link.console(format!("say {message}"));
        if message % 20 == 19 {
            ticks.push(stepper.step().unwrap());
        }
    }
    let _reply = link.manage(ManagementCall::SetSetting(setting));
    for _ in 0..5 {
        ticks.push(stepper.step().unwrap());
    }
    assert!(!drain(queue).iter().any(told), "the queue was not full");
    ticks.push(stepper.step().unwrap());
    let sent = drain(queue);
    let value = sent.iter().position(told);
    let chunks = sent
        .iter()
        .position(|c| matches!(c, PlayerCommand::Chunks(_)));
    assert!(value.is_some(), "not sent again");
    assert!(
        chunks.is_none_or(|at| value < Some(at)),
        "chunks came first"
    );
    ticks.push(stepper.step().unwrap());
    assert!(!drain(queue).iter().any(told), "sent twice");
    ticks
}

/// [`sent_again`] for a player of a world with chunks who has them, and replays it.
fn sent_again_with_chunks(setting: Setting, told: fn(&PlayerCommand) -> bool) {
    let (mut stepper, link) = kernel();
    let (_, mut queue) = join_rx(&link, "slow");
    let mut ticks = Vec::new();
    change_until_told(&mut stepper, &link, &mut ticks);
    assert!(sends_the_origin(&mut queue), "the chunk was never sent");
    ticks.extend(sent_again(&mut stepper, &link, &mut queue, setting, told));
    assert_replays(&ticks);
}

/// [`sent_again`] for a player of a world without chunks.
fn sent_again_without_chunks(setting: Setting, told: fn(&PlayerCommand) -> bool) {
    let (parts, link) = parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    let mut stepper = Stepper::new(parts, true);
    let (_, mut queue) = join_rx(&link, "slow");
    sent_again(&mut stepper, &link, &mut queue, setting, told);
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
