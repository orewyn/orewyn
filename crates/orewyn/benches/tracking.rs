//! Benchmark: one tracker tick at 100 to 50,000 items, spread and clustered,
//! with 1 and 20 players. Run with `cargo bench -p orewyn-kernel --bench
//! tracking`. The cost per entity must stay level for a given density.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    reason = "a benchmark prints"
)]

use std::hint::black_box;
use std::time::Instant;

use orewyn::kernel::EntityId;
use orewyn::kernel::entity_tracking::{EntityKind, Flags, Tracked, Tracker, Watcher};

/// `count` items; spread ones keep one item in each 8 by 8 blocks.
fn items(count: u32, spread: bool) -> Vec<Tracked> {
    let kind = EntityKind::by_name("item").unwrap();
    let side = f64::from(count).sqrt().ceil();
    let step = if spread { 8.0 } else { 0.01 };
    (0..count)
        .map(|i| {
            let i_f = f64::from(i);
            Tracked {
                id: EntityId(u64::from(i) + 1),
                kind,
                position: [(i_f % side) * step, 64.0, (i_f / side).floor() * step],
                yaw: 0.0,
                pitch: 0.0,
                head_yaw: 0.0,
                velocity: [0.0; 3],
                passenger_range: 0,
                flags: Flags::ON_GROUND,
            }
        })
        .collect()
}

fn watchers(count: u32, items: &[Tracked]) -> Vec<Watcher> {
    let every = items.len() / count as usize;
    (0..count)
        .map(|i| Watcher {
            id: EntityId(1_000_000 + u64::from(i)),
            position: items[i as usize * every].position,
            view_distance: 10,
        })
        .collect()
}

// complexity: 21, from before the limit (#1446)
fn main() {
    for (spread, label) in [(true, "spread"), (false, "clustered")] {
        for players in [1u32, 20] {
            for count in [100u32, 1_000, 10_000, 50_000] {
                let mut entities = items(count, spread);
                let watchers = watchers(players, &entities);
                let mut tracker = Tracker::default();
                tracker.tick(&entities, &watchers);
                let runs = (1_000_000 / count / players).max(10);
                let mut examined = 0;
                let started = Instant::now();
                for run in 0..runs {
                    let shift = if run % 2 == 0 { 0.1 } else { -0.1 };
                    for e in &mut entities {
                        e.position[1] += shift;
                    }
                    examined = black_box(tracker.tick(&entities, &watchers)).examined();
                }
                let ns = started.elapsed().as_nanos() as f64 / f64::from(runs);
                println!(
                    "{label:>9} {players:>2} players {count:>6} items: {:>10.0} us per tick, \
                     {:>7.1} ns per entity, {:>6.1} ns per pair",
                    ns / 1000.0,
                    ns / f64::from(count),
                    ns / (examined.max(1)) as f64,
                );
            }
        }
    }
}
