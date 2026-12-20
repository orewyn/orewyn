//! The tap inside the tick: collects the inputs a tick drains and the
//! outputs it sends, and closes each tick into a record.

use loam_model::{Input, StableHasher};

use crate::replay::{Recorder, TickRecord};
use crate::tick::State;

/// Collects one tick at a time.
pub(crate) struct Tap {
    inputs: Vec<Input>,
    pub(crate) reloads: Vec<crate::replay::ReloadRecord>,
    lines: Vec<String>,
    full: bool,
    recorder: Option<Recorder>,
    /// The record of the last closed tick.
    pub(crate) last: Option<TickRecord>,
}

impl Tap {
    pub(crate) const fn new(full: bool, recorder: Option<Recorder>) -> Self {
        Self {
            inputs: Vec::new(),
            reloads: Vec::new(),
            lines: Vec::new(),
            full,
            recorder,
            last: None,
        }
    }

    fn close(&mut self, tick: u64) {
        let mut h = StableHasher::new();
        for line in &self.lines {
            h.str(line);
        }
        let lines = std::mem::take(&mut self.lines);
        let record = TickRecord {
            tick,
            inputs: std::mem::take(&mut self.inputs),
            reload: std::mem::take(&mut self.reloads),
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

    /// Notes an output of this tick. The text is built only when recording.
    pub(crate) fn tee(&mut self, line: impl FnOnce() -> String) {
        if let Some(t) = &mut self.tap {
            t.lines.push(line());
        }
    }

    /// Closes the record of the tick that just ran.
    pub(crate) fn close_tap(&mut self) {
        let tick = self.tick;
        if let Some(t) = &mut self.tap {
            t.close(tick);
        }
    }
}
