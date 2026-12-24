//! A kernel with no thread and no clock: the replay calls `run_tick`.

use std::sync::Arc;

use crate::kernel::replay::TickRecord;
use crate::kernel::runner::{KernelParts, build_state};
use crate::kernel::stats::KernelStats;
use crate::kernel::tick::State;

/// The tick loop, driven by the caller one tick at a time.
pub struct Stepper {
    pub(crate) state: State,
}

impl Stepper {
    /// Builds a kernel that the caller drives tick by tick, with no thread,
    /// no pacing and no recorder. `full` keeps the outputs of each tick as
    /// text in its record.
    #[must_use]
    pub fn new(mut parts: KernelParts, full: bool) -> Self {
        parts.recording = None;
        let mut state = build_state(parts, &Arc::new(KernelStats::default()));
        state.tap = Some(crate::kernel::replay::Tap::new(full, None));
        Self { state }
    }

    /// Sets the chunk jobs that each world runs in the next ticks, as the recording counted
    /// them. A world that `jobs` does not name runs none.
    pub fn set_chunk_jobs(&mut self, jobs: &std::collections::BTreeMap<String, u32>) {
        for (world, chunks) in &mut self.state.chunks {
            chunks.replay_jobs(jobs.get(world).copied().unwrap_or(0));
        }
    }

    /// Sets the tick time that plugins read in the next ticks, as the recording noted it.
    pub fn set_tick_time(&mut self, micros: u32) {
        self.state.tick_times.recorded = Some(micros);
    }

    /// Runs one tick as fast as it goes and returns what the tick recorded.
    pub fn step(&mut self) -> Option<TickRecord> {
        self.state.run_tick();
        self.state.tap.as_mut().and_then(|t| t.last.take())
    }
}

impl Stepper {
    /// The world and region of a player, for tests and tools.
    #[must_use]
    pub fn region_of(&self, uuid: uuid::Uuid) -> Option<(String, crate::model::RegionKey)> {
        let entity = self.state.players.get(&uuid)?;
        self.state.parts.region_of(*entity).cloned()
    }
}
