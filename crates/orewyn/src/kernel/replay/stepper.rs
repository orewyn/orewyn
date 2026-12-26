//! A kernel with no thread and no clock: the replay calls `run_tick`.

use std::sync::Arc;

use crate::kernel::replay::TickRecord;
use crate::kernel::runner::{KernelParts, build_state};
use crate::kernel::stats::KernelStats;
use crate::kernel::tick::State;
use crate::model::Input;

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

    /// Notes nothing from here on, as an instance without a recording: a benchmark measures
    /// the ticks and not the text and the digest of their outputs. [`Self::step`] then returns
    /// `None`.
    pub fn stop_recording(&mut self) {
        self.state.tap = None;
    }

    /// What the ticks cost so far, by plugin and in all.
    #[must_use]
    pub fn stats(&self) -> &KernelStats {
        &self.state.stats
    }

    /// Sets what the next ticks take from the recording instead of measuring: the chunk
    /// steps that each world hands out and takes in, where one that `record` does not name does
    /// neither, and the
    /// tick time that plugins read.
    pub fn follow(&mut self, record: &TickRecord) {
        for (world, chunks) in &mut self.state.chunks {
            chunks.replay_jobs(record.jobs.get(world).cloned().unwrap_or_default());
        }
        self.state.tick_times.recorded = Some(record.tick_micros);
        let taken = record.inputs.iter().filter_map(|input| match input {
            Input::Taken { point, acts } => Some((*point, acts.clone())),
            _ => None,
        });
        self.state.intake.script = Some(taken.collect());
    }

    /// Runs one tick as fast as it goes and returns what the tick recorded.
    pub fn step(&mut self) -> Option<TickRecord> {
        // What the recording took since the last tick.
        self.state.intake.point = 0;
        while self
            .state
            .intake
            .script
            .as_ref()
            .is_some_and(|s| s.front().is_some_and(|b| b.0 == 0))
        {
            self.state.intake();
        }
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
