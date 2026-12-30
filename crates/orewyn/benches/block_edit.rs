//! Benchmark of block writes: a native plugin places or removes 1,024 glowstone blocks on flat
//! ground in every tick, 16 in each of 64 chunks, so that the numbers are the cost of the kernel
//! and not of WebAssembly. It prints the time of a tick and the allocations and bytes for each
//! changed block, above what an idle tick costs. Then it prints the mean tick while water
//! flows ([`flood`]). Run with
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
#[path = "block_edit/flood.rs"]
mod flood;
#[path = "block_edit/world.rs"]
mod world;

use std::alloc::System;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use common::{by, join_rx, manifest, parts_full, plugin};
use orewyn::kernel::{EventSettings, TickOutput, Worlds};
use orewyn::model::{PlayerCommand, WorldSet};
use orewyn_kernel::replay::Stepper;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use tokio::sync::mpsc::Receiver;

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const TICKS: u32 = 200;
const BLOCKS: u32 = 1_024;

/// A query, so that the kernel calls the plugin also in a tick with no events.
const CALLED: &str = "[permissions]\nrequest = [\"host:players/read\"]\n\
    [events.\"orewyn:instance/tick\"]\n[queries.players]\nread = [\"host:player/profile\"]\n";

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
            [x, world::GROUND + 1, z]
        })
        .collect()
}

/// A kernel whose plugin writes as `order` says.
fn stand(order: &Arc<Order>) -> (Stepper, Receiver<PlayerCommand>) {
    let cell: Arc<OnceLock<Arc<Worlds>>> = Arc::default();
    let (w, order) = (Arc::clone(&cell), Arc::clone(order));
    let glowstone = world::state("minecraft:glowstone");
    let at = positions();
    let (slot, _) = plugin(manifest("t:p", CALLED), move |_| {
        if let Some(worlds) = w.get()
            && order.on.load(Ordering::Relaxed)
        {
            let round = order.calls.fetch_add(1, Ordering::Relaxed);
            let blocks = if order.flood.load(Ordering::Relaxed) {
                flood::write(round)
            } else {
                let next = if round % 2 == 0 { glowstone } else { 0 };
                Some(at.iter().map(|p| (*p, next)).collect())
            };
            if let Some(blocks) = blocks {
                let world = worlds.handles().ensure_world(worlds.default_world());
                worlds.set_blocks(&by(), world, blocks, true).unwrap();
            }
        }
        Ok(TickOutput::default())
    });
    let set = WorldSet::default();
    let id = set.default.clone();
    let (mut parts, link) = parts_full(vec![slot], set, 3, EventSettings::default());
    parts.chunk_worlds = BTreeMap::from([(id, world::world())]);
    assert!(cell.set(Arc::clone(&parts.worlds)).is_ok());
    let mut stepper = Stepper::new(parts, false);
    stepper.stop_recording();
    let (_, commands) = join_rx(&link, "watcher");
    (stepper, commands)
}

/// The median time of a tick and the allocations and bytes of all ticks.
fn measure(stepper: &mut Stepper, commands: &mut Receiver<PlayerCommand>) -> (Duration, f64, f64) {
    let mut times = Vec::new();
    let (mut allocations, mut bytes) = (0, 0);
    for _ in 0..TICKS {
        let region = Region::new(ALLOC);
        let start = Instant::now();
        stepper.step();
        times.push(start.elapsed());
        let used = region.change();
        allocations += used.allocations + used.reallocations;
        bytes += used.bytes_allocated;
        // Outside the measure: what the player got is read and dropped.
        while commands.try_recv().is_ok() {}
    }
    times.sort_unstable();
    let median = times[times.len() / 2];
    (median, allocations as f64, bytes as f64)
}

fn main() {
    let order = Arc::new(Order::default());
    let (mut stepper, mut commands) = stand(&order);
    // The chunks load and the player is in.
    order.on.store(true, Ordering::Relaxed);
    for _ in 0..100 {
        stepper.step();
        std::thread::sleep(Duration::from_millis(2));
        while commands.try_recv().is_ok() {}
    }
    order.on.store(false, Ordering::Relaxed);
    measure(&mut stepper, &mut commands);
    let idle = measure(&mut stepper, &mut commands);
    order.on.store(true, Ordering::Relaxed);
    let busy = measure(&mut stepper, &mut commands);
    let changed = f64::from(TICKS * BLOCKS);
    let time = busy.0.saturating_sub(idle.0);
    println!(
        "idle tick {:?}, with {BLOCKS} changes {:?}\n\
         for each changed block: {:.2} us, {:.2} allocations, {:.0} bytes",
        idle.0,
        busy.0,
        time.as_secs_f64() * 1e6 / f64::from(BLOCKS),
        (busy.1 - idle.1) / changed,
        (busy.2 - idle.2) / changed,
    );
    let water = flood::measure(&order, &mut stepper, &mut commands);
    println!("water from 16 sources: {water:?} for each tick");
}
