//! Benchmark of scheduled ticks, in two loads. A fluid flood pours 16 water sources and takes
//! them away again, so the fluid queue always has work. Observer clocks schedule a tick each
//! every few ticks. It prints the time of a tick and the allocations above what an idle tick
//! costs. Run with `cargo bench -p orewyn --bench ticks` after `cargo xtask extract-data`.

#![expect(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::panic,
    dead_code,
    reason = "a benchmark prints"
)]

#[path = "../../orewyn-kernel/tests/it/common/mod.rs"]
mod common;
mod stand;

use stand::{Blocks, Cost, GROUND, Stand, state};

const SOURCES: i32 = 16;
/// Ticks from one pouring to the next; the water is taken away halfway.
const PERIOD: u32 = 80;
const TICKS: u32 = 4 * PERIOD;

/// The water sources, 16 blocks apart on the ground: water reaches 7.
fn pour(water: u32) -> Blocks {
    (0..SOURCES)
        .map(|i| {
            let at = |v: i32| (v - 2) * 16 + 8;
            ([at(i % 4), GROUND + 1, at(i / 4)], water)
        })
        .collect()
}

/// `count` clocks of two observers that watch each other, 64 to a chunk.
fn clocks(count: i32) -> Blocks {
    let east = state(
        "minecraft:observer",
        &[("facing", "east"), ("powered", "false")],
    );
    let west = state(
        "minecraft:observer",
        &[("facing", "west"), ("powered", "false")],
    );
    (0..count)
        .flat_map(|i| {
            let (chunk, clock) = (i / 64, i % 64);
            let x = (chunk % 4 - 2) * 16 + (clock % 4) * 4;
            let z = (chunk / 4 - 2) * 16 + clock / 4;
            [([x, GROUND + 1, z], east), ([x + 1, GROUND + 1, z], west)]
        })
        .collect()
}

/// The cost of an idle stand and of one that `writes`, after both have warmed up.
fn measure(writes: impl FnMut() -> Blocks + Send + 'static) -> (Cost, Cost) {
    let mut idle = Stand::with(true, Vec::new);
    idle.load();
    let idle = idle.measure(TICKS);
    let mut busy = Stand::with(true, writes);
    busy.load();
    busy.measure(PERIOD);
    (idle, busy.measure(TICKS))
}

fn print(load: &str, (idle, busy): (Cost, Cost), units: i32) {
    let per = f64::from(units) * f64::from(TICKS);
    println!(
        "{load}: idle tick {:?}, busy tick {:?}; for each unit and tick {:.2} allocations, {:.0} bytes",
        idle.median,
        busy.median,
        (busy.allocations - idle.allocations) / per,
        (busy.bytes - idle.bytes) / per,
    );
}

fn main() {
    let water = state("minecraft:water", &[]);
    let mut calls = 0;
    let flood = measure(move || {
        calls += 1;
        match calls % PERIOD {
            1 => pour(water),
            at if at == PERIOD / 2 + 1 => pour(0),
            _ => Vec::new(),
        }
    });
    print("16 water sources", flood, SOURCES);
    for count in [256, 1024] {
        let mut calls = 0;
        let cost = measure(move || {
            calls += 1;
            // Once the chunks are there, one observer of each clock and then the other, which
            // the first one sees.
            let half = |first: usize| clocks(count).into_iter().skip(first).step_by(2).collect();
            match calls {
                140 => half(0),
                160 => half(1),
                _ => Vec::new(),
            }
        });
        print(&format!("{count} clocks"), cost, count);
    }
}
