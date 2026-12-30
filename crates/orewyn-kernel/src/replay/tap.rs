//! The tap inside the tick: collects the inputs a tick drains and the
//! outputs it sends, and closes each tick into a record.

use std::collections::BTreeMap;

use crate::model::operations::Operations;
use crate::model::{Input, StableHasher};

use crate::kernel::replay::{ChunkJobs, Recorder, TickRecord};
use crate::kernel::tick::State;

/// Collects one tick at a time.
pub(crate) struct Tap {
    inputs: Vec<Input>,
    pub(crate) reloads: Vec<crate::kernel::replay::ReloadRecord>,
    lines: Vec<String>,
    jobs: BTreeMap<String, ChunkJobs>,
    tick_micros: u32,
    /// What plugins read of backups, pregeneration and the profiler, and whether it
    /// changed in this tick.
    operations: (Operations, bool),
    full: bool,
    recorder: Option<Recorder>,
    /// The record of the last closed tick.
    pub(crate) last: Option<TickRecord>,
}

impl Tap {
    pub(crate) fn new(full: bool, recorder: Option<Recorder>) -> Self {
        Self {
            inputs: Vec::new(),
            reloads: Vec::new(),
            lines: Vec::new(),
            jobs: BTreeMap::new(),
            tick_micros: 0,
            operations: (Operations::default(), false),
            full,
            recorder,
            last: None,
        }
    }

    fn close(&mut self, tick: u64, full_queues: Vec<(u64, u32)>) {
        let mut h = StableHasher::new();
        for line in &self.lines {
            h.str(line);
        }
        let lines = std::mem::take(&mut self.lines);
        let record = TickRecord {
            tick,
            inputs: std::mem::take(&mut self.inputs),
            reload: std::mem::take(&mut self.reloads),
            jobs: std::mem::take(&mut self.jobs),
            full_queues,
            tick_micros: self.tick_micros,
            operations: std::mem::take(&mut self.operations.1).then(|| self.operations.0.clone()),
            digest: h.finish(),
            outputs: self.full.then_some(lines),
        };
        if let Some(r) = &self.recorder {
            r.send(record.clone());
        }
        self.last = Some(record);
    }
}

impl State {
    /// Notes an input that this tick drained. The input is built only when recording.
    pub(crate) fn note(&mut self, input: impl FnOnce() -> Input) {
        if let Some(t) = &mut self.tap {
            t.inputs.push(input());
        }
    }

    /// How many inputs this tick has noted.
    pub(crate) fn noted(&self) -> usize {
        self.tap.as_ref().map_or(0, |t| t.inputs.len())
    }

    /// Puts the inputs noted after the first `from` into one that names the point they
    /// were taken at.
    pub(crate) fn taken_at(&mut self, from: usize, point: u32) {
        if let Some(t) = &mut self.tap
            && t.inputs.len() > from
        {
            let inputs = t.inputs.split_off(from);
            t.inputs.push(Input::Taken { point, inputs });
        }
    }

    /// Notes an output of this tick. The text is built only when recording.
    pub(crate) fn tee(&mut self, line: impl FnOnce() -> String) {
        if let Some(t) = &mut self.tap {
            t.lines.push(line());
        }
    }

    /// Notes the chunk steps that a world handed out and took in, in this tick.
    pub(crate) fn note_jobs(&mut self, world: String, jobs: ChunkJobs) {
        if let Some(t) = &mut self.tap {
            t.jobs.insert(world, jobs);
        }
    }

    /// Notes the tick time that plugins read in this tick.
    pub(crate) fn note_tick_time(&mut self, micros: u32) {
        if let Some(t) = &mut self.tap {
            t.tick_micros = micros;
        }
    }

    /// Notes what plugins read of the instance's operations, when it changed.
    pub(crate) fn note_operations(&mut self, operations: &Operations) {
        if let Some(t) = &mut self.tap
            && t.operations.0 != *operations
        {
            t.operations = (operations.clone(), true);
        }
    }

    /// Closes the record of the tick that just ran.
    pub(crate) fn close_tap(&mut self) {
        let tick = self.tick;
        let full_queues = self.take_full_queues();
        if let Some(t) = &mut self.tap {
            t.close(tick, full_queues);
        }
    }
}
