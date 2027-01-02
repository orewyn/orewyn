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
    // test surface: benchmarks measure the ticks without a recording.
    pub fn stop_recording(&mut self) {
        self.state.tap = None;
    }

    /// Runs the plugins as a live instance does, and no longer in step with the tick: the
    /// tick waits at most `deadline` for a call in step, and for no periodic save.
    // test surface: benchmarks measure what a tick of a live instance costs.
    pub fn out_of_step(&mut self, deadline: std::time::Duration) {
        self.state.cfg.call_deadline = Some(deadline);
    }

    /// What the ticks cost so far, by plugin and in all.
    #[must_use]
    pub fn stats(&self) -> &KernelStats {
        &self.state.stats
    }

    /// Sets what the next tick takes from the recording instead of measuring: the chunk
    /// steps that each world hands out and takes in, where one that `record` does not name does
    /// neither, the tick time that plugins read, and the sends that find a player's command
    /// queue full.
    pub fn follow(&mut self, record: &TickRecord) {
        for (world, chunks) in &mut self.state.chunks {
            chunks.replay_jobs(record.jobs.get(world).cloned().unwrap_or_default());
        }
        self.state.follow_sends(record);
        self.state.tick_times.recorded = Some(record.tick_micros);
        let held = self.state.tick_times.operations.get_or_insert_default();
        if let Some(changed) = &record.operations {
            held.clone_from(changed);
        }
        let taken = record.inputs.iter().filter_map(|input| match input {
            Input::Taken { point, inputs } => Some((*point, inputs.clone())),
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
    /// Whether the section of a column of blocks of a world is active, for tests and tools.
    #[must_use]
    pub fn is_active(&self, world: &str, x: i32, z: i32) -> bool {
        self.state.activity.is_active(world, x, z)
    }
}
