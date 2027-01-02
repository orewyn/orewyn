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
    commands: Vec<Receiver<PlayerCommand>>,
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
        let mut writes = writes;
        Self::of(1, redstone, move |worlds| {
            let blocks = writes();
            if !blocks.is_empty() {
                let world = worlds.handles().ensure_world(worlds.default_world());
                worlds
                    .set_blocks(&crate::common::by(), world, blocks, true)
                    .unwrap();
            }
        })
    }

    /// A kernel with `players` players at the spawn, whose plugin does `each_tick`.
    pub(crate) fn of(
        players: usize,
        redstone: bool,
        each_tick: impl FnMut(&Worlds) + Send + 'static,
    ) -> Self {
        let cell: Arc<OnceLock<Arc<Worlds>>> = Arc::default();
        let w = Arc::clone(&cell);
        let each_tick = std::sync::Mutex::new(each_tick);
        let (slot, _) = plugin(manifest("t:p", CALLED), move |_| {
            if let Some(worlds) = w.get() {
                each_tick.lock().unwrap()(worlds);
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
        let commands = (0..players)
            .map(|i| join_rx(&link, &format!("watcher{i}")).1)
            .collect();
        Self { stepper, commands }
    }

    /// Steps until the chunks are loaded and the player is in.
    pub(crate) fn load(&mut self) {
        for _ in 0..100 {
            self.stepper.step();
            std::thread::sleep(Duration::from_millis(2));
            self.drain();
        }
    }

    /// What the players got is read and dropped.
    fn drain(&mut self) {
        for commands in &mut self.commands {
            while commands.try_recv().is_ok() {}
        }
    }

    /// The nanoseconds that `step` of the tick takes, on average over `ticks` ticks.
    pub(crate) fn step_time(&mut self, step: &str, ticks: u32) -> u64 {
        let _ = self.stepper.stats().steps().take();
        for _ in 0..ticks {
            self.stepper.step();
            self.drain();
        }
        let all = self.stepper.stats().steps().take();
        all.get(step).copied().unwrap_or(0) / u64::from(ticks)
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
            self.drain();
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
