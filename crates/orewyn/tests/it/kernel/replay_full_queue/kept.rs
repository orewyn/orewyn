//! What the kernel cannot read back is kept for a client that is behind, and sent in order.

use orewyn_kernel::PlayerSettings;
use orewyn_model::model::{
    Acted, ClientAction, CombatCommand, EffectCommand, Face, Hand, PlayerCommand, UseOnBlock,
    WorldEffect,
};
use orewyn_shared::world::behaviour::Effect;
use tokio::sync::mpsc::error::TryRecvError;

use super::{
    assert_replays_in, change_until_told, drain, kernel_with, sends_the_origin, sent_again,
};
use crate::kernel::common::join_rx;

/// Runs `line` while the queue of the player `slow` is full: what `told` matches comes once
/// the queue has room, and the recording replays.
fn kept(line: &str, told: fn(&PlayerCommand) -> bool) {
    let (mut stepper, edge) = kernel_with(PlayerSettings::default());
    let (_, mut queue) = join_rx(&edge, "slow");
    let mut ticks = Vec::new();
    change_until_told(&mut stepper, &edge, &mut ticks);
    assert!(sends_the_origin(&mut queue), "the chunk was never sent");
    let change = || edge.console(line.to_owned());
    ticks.extend(sent_again(&mut stepper, &edge, &mut queue, change, told));
    assert_replays_in(PlayerSettings::default(), &ticks);
}

#[test]
fn an_effect_that_did_not_fit_is_sent_again() {
    kept("effect give slow speed", |c| {
        matches!(
            c,
            PlayerCommand::Combat(CombatCommand::Effects(EffectCommand::Show(_)))
        )
    });
}

#[test]
fn a_teleport_that_did_not_fit_is_sent_again() {
    kept("tp slow 3 80 3", |c| {
        matches!(c, PlayerCommand::Teleport { .. })
    });
}

#[test]
fn a_kick_that_did_not_fit_is_sent_again() {
    kept("kick slow", |c| {
        matches!(c, PlayerCommand::Kick(_) | PlayerCommand::Disconnect(_))
    });
}

#[test]
fn a_chest_lid_that_did_not_fit_is_sent_again() {
    let (mut stepper, edge) = kernel_with(PlayerSettings::default());
    let (uuid, mut queue) = join_rx(&edge, "slow");
    let mut ticks = Vec::new();
    change_until_told(&mut stepper, &edge, &mut ticks);
    assert!(sends_the_origin(&mut queue), "the chunk was never sent");
    edge.console("tp slow 0.5 70 0.5".to_owned());
    edge.console("setblock 2 70 0 chest".to_owned());
    ticks.push(stepper.step().unwrap());
    let click = ClientAction::UseOnBlock(UseOnBlock {
        hand: Hand::Main,
        block: [2, 70, 0],
        face: Face::Up,
        cursor: [0.5, 0.875, 0.5],
        inside: false,
        sequence: 1,
    });
    // The lid opens with a block event, which the client keeps until the next one.
    let open = || edge.acted(Acted::new(uuid, click).unwrap());
    ticks.extend(sent_again(&mut stepper, &edge, &mut queue, open, |c| {
        matches!(
            c,
            PlayerCommand::Effect(WorldEffect {
                effect: Effect::Block { .. },
                ..
            })
        )
    }));
    assert_replays_in(PlayerSettings::default(), &ticks);
}

#[test]
fn a_client_too_far_behind_is_disconnected() {
    let (mut stepper, edge) = kernel_with(PlayerSettings::default());
    let (_, mut queue) = join_rx(&edge, "slow");
    let mut ticks = Vec::new();
    change_until_told(&mut stepper, &edge, &mut ticks);
    // More teleports than the queue and what is kept beside it hold.
    for n in 0..1500 {
        edge.console(format!("tp slow {} 80 3", n % 7));
        if n % 20 == 19 {
            ticks.push(stepper.step().unwrap());
        }
    }
    ticks.push(stepper.step().unwrap());
    drain(&mut queue);
    assert_eq!(queue.try_recv(), Err(TryRecvError::Disconnected));
    assert_replays_in(PlayerSettings::default(), &ticks);
}
