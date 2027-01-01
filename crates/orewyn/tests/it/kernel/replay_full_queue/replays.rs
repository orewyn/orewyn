//! What a recording does on a kernel that has no client.

use orewyn_kernel::PlayerSettings;
use orewyn_kernel::replay::{Stepper, TickRecord};
use orewyn_model::model::{EdgeLink, Fed};

use super::kernel_with;

/// Runs the recorded inputs in a new kernel, which has no client, and compares each tick.
pub(super) fn assert_replays(recorded: &[TickRecord]) {
    assert_replays_in(PlayerSettings::default(), recorded);
}

/// [`assert_replays`] in a kernel with these settings of players.
pub(super) fn assert_replays_in(players: PlayerSettings, recorded: &[TickRecord]) {
    assert_replays_on(kernel_with(players), recorded);
}

/// [`assert_replays`] on a kernel that has not stepped yet.
pub(super) fn assert_replays_on((mut again, link): (Stepper, EdgeLink), recorded: &[TickRecord]) {
    let mut held = Vec::new();
    for record in recorded {
        for input in &record.inputs {
            if let fed @ Fed::Commands(_) = link.feed(input.clone()) {
                held.push(fed);
            }
        }
        again.follow(record);
        let replayed = again.step().unwrap();
        assert_eq!(replayed.outputs, record.outputs, "tick {}", record.tick);
    }
}
