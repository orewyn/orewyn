//! Expanding the steps of a behaviour into timed actions.

use crate::tools::bench::behaviour::{Behaviour, Step};
use crate::tools::bench::rng::SplitMix64;
use crate::tools::bench::scenario::Arrival;

use super::Action;

/// The tick on which the player at `index` of `count` arrives.
pub(super) fn arrival(pattern: &Arrival, index: u64, count: u64, rng: &mut SplitMix64) -> u32 {
    let tick = match *pattern {
        Arrival::AtOnce => 0,
        Arrival::Ramp { over_ticks } => index * u64::from(over_ticks) / count.max(1),
        Arrival::SeededJitter { window_ticks } => rng.below(u64::from(window_ticks)),
    };
    u32::try_from(tick).unwrap_or(u32::MAX)
}

/// The steps of `behaviour` as actions, from tick `start` to `horizon`.
pub(super) fn expand(
    behaviour: &Behaviour,
    start: u32,
    horizon: u32,
    burst: Option<u64>,
    rng: &mut SplitMix64,
) -> Vec<(u32, Action)> {
    let mut out = Vec::new();
    let mut origin = start;
    let mut cycle = 0u32;
    while origin <= horizon {
        let mut again = None;
        for step in &behaviour.steps {
            if let Step::Repeat { at } = step {
                again = Some(*at);
            } else {
                emit(step, origin, cycle, horizon, burst, rng, &mut out);
            }
        }
        match again {
            Some(at) => {
                origin = origin.saturating_add(at);
                cycle += 1;
            }
            None => break,
        }
    }
    out.retain(|(t, _)| *t <= horizon);
    out
}

fn emit(
    step: &Step,
    origin: u32,
    cycle: u32,
    horizon: u32,
    burst: Option<u64>,
    rng: &mut SplitMix64,
    out: &mut Vec<(u32, Action)>,
) {
    let mut push = |at: u32, action: Action| out.push((origin.saturating_add(at), action));
    match *step {
        Step::Join { at } => push(at, Action::Join { cycle }),
        Step::Leave { at } => push(at, Action::Leave),
        Step::Ping { at } => push(at, Action::Ping),
        Step::Wait { .. } | Step::Repeat { .. } => {}
        Step::Send {
            at,
            ref packet,
            every,
            until,
            burst: own,
        } => {
            let packet = crate::tools::testclient::SEND_NAMES
                .iter()
                .position(|n| *n == packet)
                .unwrap_or(0);
            let burst = burst.map_or_else(
                || own.unwrap_or(1),
                |b| u32::try_from(b).unwrap_or(u32::MAX),
            );
            for t in ticks(at, every, until, horizon.saturating_sub(origin)) {
                push(
                    t,
                    Action::Send {
                        packet,
                        seed: rng.next_u64(),
                        burst,
                    },
                );
            }
        }
        Step::Move {
            at,
            every,
            until,
            spread,
            fly,
            stroll,
        } => {
            let every = every.or(Some(1));
            for t in ticks(at, every, until, horizon.saturating_sub(origin)) {
                push(
                    t,
                    Action::Move {
                        seed: rng.next_u64(),
                        spread: spread.unwrap_or(0),
                        fly: fly.unwrap_or(0),
                        stroll: stroll.unwrap_or(false),
                    },
                );
            }
        }
    }
}

/// The ticks of a step: `at`, then every `every` up to `until` (or `room`).
fn ticks(at: u32, every: Option<u32>, until: Option<u32>, room: u32) -> Vec<u32> {
    let Some(every) = every else {
        return vec![at];
    };
    let last = until.unwrap_or(room);
    let mut t = at;
    let mut out = Vec::new();
    while t <= last {
        out.push(t);
        t = t.saturating_add(every.max(1));
        if t == u32::MAX {
            break;
        }
    }
    out
}
