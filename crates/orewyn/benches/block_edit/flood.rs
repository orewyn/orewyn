//! Flowing water: 16 sources on the ground, placed and taken away again, so that the fluid
//! ticks read the blocks around each cell all the time.

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::{GROUND, Order, Stand, state};

/// The ticks of one round: the water flows, and after half of them it runs dry.
const ROUND: u64 = 120;
/// The measured rounds.
const ROUNDS: u32 = 20;

/// What the plugin writes in its call `call`: the sources, or the air that takes them away.
pub(crate) fn write(call: u64) -> Option<Vec<([i32; 3], u32)>> {
    let water = match call % ROUND {
        0 => state("minecraft:water", &[]),
        half if half == ROUND / 2 => 0,
        _ => return None,
    };
    // 16 sources far enough apart that their water does not meet.
    let at = |i: i32| [(i % 4) * 20 - 30, GROUND + 1, (i / 4) * 20 - 30];
    Some((0..16).map(|i| (at(i), water)).collect())
}

/// The mean time of a tick while the water flows and runs dry.
pub(crate) fn measure(order: &Order, stand: &mut Stand) -> Duration {
    order.flood.store(true, Ordering::Relaxed);
    order.calls.store(0, Ordering::Relaxed);
    let round = u32::try_from(ROUND).unwrap_or(u32::MAX);
    // The first round is not measured.
    stand.measure(round);
    stand.measure(round * ROUNDS).mean
}
