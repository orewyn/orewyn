//! The runs of `pregenerate`: each tick a run asks for the next chunks of its area, counts the
//! ones that are done, and records how far it is once storage holds them
//! ([ADR-0334](../../../docs/adr/ADR-0334-pregeneration.md)).

use orewyn_model::clock::SharedClock;
use std::collections::BTreeMap;
use std::time::Instant;

use crate::kernel::chunks::{Reports, WorldChunks};
use crate::kernel::tick::State;
use crate::model::pregen::Run;

mod missing;
use missing::Missing;

/// The chunks of a run in one request: 8 columns of a band. The order of their steps depends on
/// what one request holds, so it must not depend on how fast chunks are done.
const UNIT: u64 = 128;
/// The chunks of a run that are asked for at once: enough for every worker to have steps to
/// take far from those of the others, and few enough to stay small beside the views of the
/// players.
// ponytail: a fixed number, so a machine with many more than 4 threads is not used in full.
// Upgrade path: a number that follows the number of threads.
const AT_ONCE: u64 = 3 * UNIT;
/// Ticks between the lines that the log gets.
const LOG_EVERY: u64 = 600;
/// Ticks with no chunk done, after which a run that failed chunks hold up is paused.
const STUCK: u64 = 1200;

/// A run as the kernel works on it.
#[derive(Debug)]
pub(crate) struct Active {
    pub run: Run,
    /// How many chunks, in order, are done.
    pub done: u64,
    /// The chunks before this index have been asked for.
    asked: u64,
    /// The chunks that could not be loaded or generated.
    missing: Missing,
    /// When `done` started to count, and from where, for the speed.
    since: (Instant, u64),
    time: SharedClock,
    /// Ticks since `done` last rose.
    idle: u64,
}

impl Active {
    pub(crate) fn new(run: Run, time: SharedClock) -> Self {
        Self {
            run,
            done: run.saved,
            asked: run.saved,
            missing: Missing::default(),
            since: (time.now(), run.saved),
            time,
            idle: 0,
        }
    }

    pub(crate) fn finished(&self) -> bool {
        self.done >= self.run.area.count()
    }

    fn asked_all(&self) -> bool {
        self.asked >= self.run.area.count()
    }

    /// Where the run stands, in words.
    pub(crate) fn progress(&self) -> String {
        let (done, total) = (self.done, self.run.area.count());
        let percent = done.saturating_mul(100) / total.max(1);
        let mut out = format!("{done} of {total} chunks ({percent}%)");
        let seconds = self.time.since(self.since.0).as_secs();
        let made = done - self.since.1;
        if !self.run.paused && !self.finished() && seconds > 0 && made >= seconds {
            let speed = made / seconds;
            let minutes = (total - done).div_ceil(speed.saturating_mul(60));
            out = format!("{out}, {speed} chunks/s, about {minutes} min left");
        }
        self.missing.tell(&mut out);
        out
    }

    /// Takes back every request.
    pub(crate) fn withdraw(&mut self, chunks: &mut WorldChunks) {
        for chunk in (self.done..self.asked).filter_map(|i| self.run.area.chunk(i)) {
            chunks.withdraw(chunk);
        }
        self.asked = self.done;
    }

    /// Starts to count the speed again.
    pub(crate) fn resumed(&mut self) {
        self.run.paused = false;
        self.since = (self.time.now(), self.done);
        self.idle = 0;
    }

    /// Counts the chunks that are done and asks for the next ones.
    fn advance(&mut self, chunks: &mut WorldChunks) {
        self.idle += 1;
        while self.done < self.asked {
            let Some(chunk) = self.run.area.chunk(self.done) else {
                break;
            };
            let Some(ok) = chunks.settled(chunk) else {
                break;
            };
            chunks.withdraw(chunk);
            if !ok {
                self.missing.add(chunk);
            }
            self.done += 1;
            self.idle = 0;
        }
        while !self.asked_all() {
            // A run that goes on in the middle of a unit asks for the rest of it.
            let end = (self.asked / UNIT + 1) * UNIT;
            if end > self.done.saturating_add(AT_ONCE) {
                break;
            }
            let unit = self.asked..end.min(self.run.area.count());
            let unit: Vec<_> = unit.filter_map(|i| self.run.area.chunk(i)).collect();
            chunks.request(&unit);
            self.asked = end.min(self.run.area.count());
        }
    }
}

/// The runs of every world.
#[derive(Debug, Default)]
pub(crate) struct Pregeneration {
    pub all: BTreeMap<String, Active>,
    /// Whether the saved runs have been read.
    read: bool,
}

impl State {
    /// Moves the chunks of each world forward, with the runs asking for theirs first.
    pub(crate) fn tick_chunks_and_runs(&mut self, saves: bool) -> Reports {
        self.tick_pregeneration();
        let changed = self.tick_chunks();
        // Right after the chunks: what this tick saved is still clean.
        // A held world saved nothing.
        if saves && !self.health.backups.copying() {
            self.checkpoint_pregeneration();
        }
        changed
    }

    /// Reads the saved runs, the first time.
    fn read_runs(&mut self) {
        if std::mem::replace(&mut self.pregeneration.read, true) {
            return;
        }
        let Some(saved) = &self.commands.pregeneration else {
            return;
        };
        match saved.read() {
            Ok(runs) => {
                for (world, run) in runs {
                    self.pregeneration
                        .all
                        .insert(world, Active::new(run, self.events.clock()));
                }
            }
            Err(e) => {
                tracing::warn!(exception.message = %e, "the pre-generation runs were not read");
            }
        }
    }

    /// One tick of every run.
    fn tick_pregeneration(&mut self) {
        self.read_runs();
        let log = self.tick.is_multiple_of(LOG_EVERY);
        let mut stuck = false;
        for (world, active) in &mut self.pregeneration.all {
            let Some(chunks) = self.chunks.get_mut(world) else {
                continue;
            };
            if active.run.paused || active.finished() || !chunks.keeps_generated() {
                continue;
            }
            // What a held world generates cannot unload, so the run waits for the copy.
            if chunks.backing_up {
                continue;
            }
            active.advance(chunks);
            if active.finished() {
                tracing::info!(
                    target: "orewyn::console",
                    "Finished pregenerating {world}: {}",
                    active.progress()
                );
            } else if active.idle >= STUCK && chunks.any_failed() {
                tracing::error!(
                    minecraft.world.id = %world,
                    "pre-generation is paused: chunks that failed hold it up"
                );
                active.withdraw(chunks);
                active.run.paused = true;
                stuck = true;
            } else if log {
                tracing::info!(
                    target: "orewyn::console",
                    "Pregenerating {world}: {}",
                    active.progress()
                );
            }
        }
        if stuck {
            self.save_runs();
        }
    }

    /// Records how far each run is, after its worlds were saved. A run of a world that could
    /// not save every chunk keeps what it last recorded, and a finished one that is recorded
    /// goes.
    pub(crate) fn checkpoint_pregeneration(&mut self) -> Vec<String> {
        if self.pregeneration.all.is_empty() {
            return Vec::new();
        }
        for (world, active) in &mut self.pregeneration.all {
            if self.chunks.get(world).is_some_and(|c| c.unsaved() == 0) {
                active.run.saved = active.done;
            }
        }
        self.pregeneration
            .all
            .retain(|_, a| a.run.saved < a.run.area.count());
        self.save_runs()
    }

    /// Writes the runs, and returns what was not written.
    pub(crate) fn save_runs(&mut self) -> Vec<String> {
        let Some(saved) = &self.commands.pregeneration else {
            return Vec::new();
        };
        let runs = self.pregeneration.all.iter();
        let runs = runs.map(|(w, a)| (w.clone(), a.run)).collect();
        match saved.write(&runs) {
            Ok(()) => Vec::new(),
            Err(e) => {
                tracing::warn!(exception.message = %e, "the pre-generation runs were not saved");
                vec!["the pre-generation runs".to_owned()]
            }
        }
    }
}
