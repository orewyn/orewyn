//! A kernel on flat ground with one player and a native plugin that writes blocks as a benchmark
//! says, and what its ticks cost. The plugin is native, so that the numbers are the cost of the
//! kernel and not of WebAssembly.

#![expect(clippy::cast_precision_loss, reason = "counts far below 2^52")]

mod world;

use std::alloc::System;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use orewyn::kernel::{EventSettings, TickOutput, Worlds};
use orewyn::model::{PlayerCommand, WorldSet};
use orewyn_kernel::replay::Stepper;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use tokio::sync::mpsc::Receiver;

use crate::common::{join_rx, manifest, parts_full, plugin};

pub(crate) use world::{GROUND, state};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// A query, so that the kernel calls the plugin also in a tick with no events.
const CALLED: &str = "[permissions]\nrequest = [\"host:players/read\"]\n\
    [events.\"orewyn:instance/tick\"]\n[queries.players]\nread = [\"host:player/profile\"]\n";

/// Blocks to set, each with its state, without events.
pub(crate) type Blocks = Vec<([i32; 3], u32)>;

pub(crate) struct Stand {
    stepper: Stepper,
    commands: Receiver<PlayerCommand>,
}

/// The cost of a number of ticks: the median time of one, and the allocations and bytes of all.
#[derive(Clone, Copy)]
pub(crate) struct Cost {
    pub(crate) median: Duration,
    pub(crate) mean: Duration,
    pub(crate) allocations: f64,
    pub(crate) bytes: f64,
}

impl Stand {
    /// A kernel whose plugin is asked in every tick which blocks to set.
    pub(crate) fn new(writes: impl FnMut() -> Blocks + Send + 'static) -> Self {
        Self::with(false, writes)
    }

    /// As [`Self::new`], and with `redstone` circuits run.
    pub(crate) fn with(redstone: bool, writes: impl FnMut() -> Blocks + Send + 'static) -> Self {
        let cell: Arc<OnceLock<Arc<Worlds>>> = Arc::default();
        let w = Arc::clone(&cell);
        let writes = std::sync::Mutex::new(writes);
        let (slot, _) = plugin(manifest("t:p", CALLED), move |_| {
            if let Some(worlds) = w.get() {
                let blocks = writes.lock().unwrap()();
                if !blocks.is_empty() {
                    let world = worlds.handles().ensure_world(worlds.default_world());
                    worlds
                        .set_blocks(&crate::common::by(), world, blocks, true)
                        .unwrap();
                }
            }
            Ok(TickOutput::default())
        });
        let set = WorldSet::default();
        let id = set.default.clone();
        let (mut parts, link) = parts_full(vec![slot], set, 3, EventSettings::default());
        parts.chunk_worlds = BTreeMap::from([(id, world::world(redstone))]);
        assert!(cell.set(Arc::clone(&parts.worlds)).is_ok());
        let mut stepper = Stepper::new(parts, false);
        stepper.stop_recording();
        let (_, commands) = join_rx(&link, "watcher");
        Self { stepper, commands }
    }

    /// Steps until the chunks are loaded and the player is in.
    pub(crate) fn load(&mut self) {
        for _ in 0..100 {
            self.stepper.step();
            std::thread::sleep(Duration::from_millis(2));
            while self.commands.try_recv().is_ok() {}
        }
    }

    pub(crate) fn measure(&mut self, ticks: u32) -> Cost {
        let mut times = Vec::new();
        let (mut allocations, mut bytes) = (0, 0);
        for _ in 0..ticks {
            let region = Region::new(ALLOC);
            let start = Instant::now();
            self.stepper.step();
            times.push(start.elapsed());
            let used = region.change();
            allocations += used.allocations + used.reallocations;
            bytes += used.bytes_allocated;
            // Outside the measure: what the player got is read and dropped.
            while self.commands.try_recv().is_ok() {}
        }
        times.sort_unstable();
        Cost {
            median: times[times.len() / 2],
            mean: times.iter().sum::<Duration>() / ticks,
            allocations: allocations as f64,
            bytes: bytes as f64,
        }
    }
}
