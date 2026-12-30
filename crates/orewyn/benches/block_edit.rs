//! Benchmark of block writes: a native plugin places or removes 1,024 glowstone blocks on flat
//! ground in every tick, 16 in each of 64 chunks, so that the numbers are the cost of the kernel
//! and not of WebAssembly. It prints the time of a tick and the allocations and bytes for each
//! changed block, above what an idle tick costs. Then it prints the mean tick while water
//! flows ([`flood`]). Run with
//! `cargo bench -p orewyn --bench block_edit` after `cargo xtask extract-data`.

#![expect(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::panic,
    dead_code,
    reason = "a benchmark prints"
)]

#[path = "../../orewyn-kernel/tests/it/common/mod.rs"]
mod common;
#[path = "block_edit/flood.rs"]
mod flood;
mod stand;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use stand::{GROUND, Stand, state};

const TICKS: u32 = 200;
const BLOCKS: u32 = 1_024;

/// What the plugin does in a tick: nothing, or one write of [`BLOCKS`] blocks.
#[derive(Default)]
struct Order {
    on: AtomicBool,
    /// Whether it writes the water of [`flood`] and not the glowstone.
    flood: AtomicBool,
    calls: AtomicU64,
}

/// The positions: 4 by 4 in each of 8 by 8 chunks, one block above the ground.
fn positions() -> Vec<[i32; 3]> {
    (0..i32::try_from(BLOCKS).unwrap())
        .map(|i| {
            let (chunk, block) = (i / 16, i % 16);
            let x = (chunk % 8 - 4) * 16 + (block % 4) * 4;
            let z = (chunk / 8 - 4) * 16 + (block / 4) * 4;
            [x, GROUND + 1, z]
        })
        .collect()
}

fn main() {
    let order = Arc::new(Order::default());
    let glowstone = state("minecraft:glowstone", &[]);
    let (asked, at) = (Arc::clone(&order), positions());
    let mut stand = Stand::new(move || {
        if !asked.on.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let call = asked.calls.fetch_add(1, Ordering::Relaxed);
        if asked.flood.load(Ordering::Relaxed) {
            return flood::write(call).unwrap_or_default();
        }
        let next = if call % 2 == 0 { glowstone } else { 0 };
        at.iter().map(|p| (*p, next)).collect()
    });
    // The chunks load and the player is in.
    order.on.store(true, Ordering::Relaxed);
    stand.load();
    order.on.store(false, Ordering::Relaxed);
    stand.measure(TICKS);
    let idle = stand.measure(TICKS);
    order.on.store(true, Ordering::Relaxed);
    let busy = stand.measure(TICKS);
    let changed = f64::from(TICKS * BLOCKS);
    let time = busy.median.saturating_sub(idle.median);
    println!(
        "idle tick {:?}, with {BLOCKS} changes {:?}\n\
         for each changed block: {:.2} us, {:.2} allocations, {:.0} bytes",
        idle.median,
        busy.median,
        time.as_secs_f64() * 1e6 / f64::from(BLOCKS),
        (busy.allocations - idle.allocations) / changed,
        (busy.bytes - idle.bytes) / changed,
    );
    let water = flood::measure(&order, &mut stand);
    println!("water from 16 sources: {water:?} for each tick");
}
