//! Benchmark of block writes: a native plugin places or removes 1,024 glowstone blocks on flat
//! ground in every tick, 16 in each of 64 chunks, so that the numbers are the cost of the kernel
//! and not of WebAssembly. It prints the time of a tick and the allocations and bytes for each
//! changed block, above what an idle tick costs. Run with
//! `cargo bench -p orewyn --bench block_edit` after `cargo xtask extract-data`.

#![expect(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::panic,
    dead_code,
    reason = "a benchmark prints"
)]

#[path = "../../orewyn-kernel/tests/it/common/mod.rs"]
mod common;
mod stand;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use stand::{GROUND, Stand, state};

const TICKS: u32 = 200;
const BLOCKS: u32 = 1_024;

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
    let on = Arc::new(AtomicBool::new(true));
    let glowstone = state("minecraft:glowstone", &[]);
    let (order, at, mut calls) = (Arc::clone(&on), positions(), 0_u64);
    let mut stand = Stand::new(move || {
        if !order.load(Ordering::Relaxed) {
            return Vec::new();
        }
        calls += 1;
        let next = if calls % 2 == 1 { glowstone } else { 0 };
        at.iter().map(|p| (*p, next)).collect()
    });
    stand.load();
    on.store(false, Ordering::Relaxed);
    stand.measure(TICKS);
    let idle = stand.measure(TICKS);
    on.store(true, Ordering::Relaxed);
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
}
