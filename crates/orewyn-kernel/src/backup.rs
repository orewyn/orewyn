//! Backups ([ADR-0452](../../../docs/adr/ADR-0452-backups-copy-the-world-folders.md)). At the end
//! of a tick everything goes to the writers as it is, and the files are copied once it is
//! written, both beside the ticks
//! ([ADR-3943](../../../docs/adr/ADR-3943-backups-and-full-saves-write-beside-the-ticks.md)).
//! Until the copy is done no other chunk of a copied world is written: changes wait in memory.

use orewyn_model::clock::sleep_blocking;
use std::sync::Arc;
use std::time::Duration;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::commands::Source;
use crate::kernel::saving::Writing;
use crate::kernel::tick::State;
use crate::model::Notice;
use crate::model::backup::{BackupStore, Copying};

/// The backup that runs.
struct Running {
    copy: Box<dyn Copying>,
    /// The save that the copy waits for; `None` once the files are copied.
    writing: Option<Writing>,
    /// Who asked; `None` for the schedule.
    by: Option<Source>,
    /// Runs from the save to the end of the copy, over many ticks.
    span: tracing::Span,
}

/// A backup that waits for the end of the tick.
struct Asked {
    by: Option<Source>,
}

/// The backups that are asked for and running.
#[derive(Default)]
pub(crate) struct Backups {
    /// A backup that starts at the end of this tick.
    asked: Option<Asked>,
    running: Option<Running>,
    /// How many have ended.
    pub(crate) ended: u64,
    /// How the last one ended.
    pub(crate) last: Option<Result<String, String>>,
    /// The complete backups, once they have been listed; `None` lists them again.
    pub(crate) names: Option<Arc<[String]>>,
}

impl Backups {
    pub(crate) fn busy(&self) -> bool {
        self.asked.is_some() || self.running.is_some()
    }

    pub(crate) fn copying(&self) -> bool {
        self.running.is_some()
    }

    pub(crate) fn ask(&mut self, by: Option<Source>) {
        self.asked = Some(Asked { by });
    }
}

impl State {
    /// Asks for a backup at the end of this tick, or says why none can start.
    pub(crate) fn request_backup(&mut self, by: Option<Source>) -> Result<(), &'static str> {
        let Some(store) = &self.commands.backups else {
            return Err("This instance makes no backups");
        };
        if store.is_empty() {
            return Err("Nothing is saved, so there is nothing to back up");
        }
        if self.health.backups.busy() {
            return Err("A backup runs already");
        }
        self.health.backups.ask(by);
        Ok(())
    }

    /// Ends a copy that is done, and starts the one that is asked for or due.
    pub(crate) fn tick_backup(&mut self) {
        self.copy_once_written();
        let running = self.health.backups.running.as_ref();
        if running.is_some_and(|r| r.writing.is_none() && r.copy.is_done()) {
            self.finish_backup();
        }
        let Some(store) = self.commands.backups.clone() else {
            return self.tick_full_saves();
        };
        let every = store.interval();
        if every > 0 && self.tick.is_multiple_of(every) && !store.is_empty() {
            if self.health.backups.busy() {
                tracing::warn!("a scheduled backup was left out: the last one still runs");
            } else {
                self.health.backups.ask(None);
            }
        }
        // Before a new backup, so that no save waits for one backup after another.
        self.tick_full_saves();
        if let Some(Asked { by }) = self.health.backups.asked.take() {
            self.start_backup(store, by);
        }
    }

    fn start_backup(&mut self, store: Arc<dyn BackupStore>, by: Option<Source>) {
        let span = tracing::info_span!(parent: None, "minecraft.backup");
        self.notify(Notice::BackupStarted);
        let writing = self.snapshot_all();
        let mut worlds = store.worlds();
        let saved = |id: &&String| self.worlds.row(id).is_some_and(|r| r.saved);
        worlds.extend(self.chunks.keys().filter(saved).cloned());
        match store.start() {
            Ok(copy) => {
                self.hold_writes(&worlds, true);
                let writing = Some(writing);
                self.health.backups.running = Some(Running {
                    copy,
                    writing,
                    by,
                    span,
                });
            }
            Err(why) => {
                self.end_snapshot(writing);
                self.backup_done(by.as_ref(), Err(why));
            }
        }
    }

    /// Lets the copy read the chunks, once storage has those of the start.
    fn copy_once_written(&mut self) {
        let running = self.health.backups.running.as_ref();
        let writing = running.and_then(|r| r.writing.as_ref());
        if !writing.is_some_and(|w| self.has_written(w)) {
            return;
        }
        let Some(mut running) = self.health.backups.running.take() else {
            return;
        };
        let unsaved = running.writing.take().map(|w| self.end_snapshot(w));
        if unsaved.is_some_and(|u| !u.is_empty()) {
            // The copy was never released: waiting for it ends it and removes what it made.
            let _ = running.copy.wait();
            self.release_writes();
            let why = Err("not everything was saved".to_owned());
            return self.backup_done(running.by.as_ref(), why);
        }
        running.copy.release();
        self.health.backups.running = Some(running);
    }

    /// Waits for the backup that runs, and lets the worlds be written again. A stop waits
    /// here, and so does what must write a chunk now.
    // ponytail: the tick stands while it waits. Upgrade path: copy changed region files only.
    pub(crate) fn finish_backup(&mut self) {
        let writing = self.health.backups.running.as_ref();
        if writing.is_some_and(|r| r.writing.is_some()) {
            self.chunks
                .values_mut()
                .for_each(WorldChunks::finish_writes);
            self.copy_once_written();
        }
        let Some(running) = self.health.backups.running.take() else {
            return;
        };
        while !running.copy.is_done() {
            // The watchdog must not take the wait for a tick that is stuck.
            self.stats.liveness.beat();
            sleep_blocking(Duration::from_millis(50));
        }
        let done = running.copy.wait();
        let _in = running.span.enter();
        self.release_writes();
        self.backup_done(running.by.as_ref(), done);
    }

    fn release_writes(&mut self) {
        let worlds: Vec<String> = self.chunks.keys().cloned().collect();
        self.hold_writes(&worlds, false);
    }

    fn hold_writes(&mut self, worlds: &[String], held: bool) {
        for world in worlds {
            if let Some(chunks) = self.chunks.get_mut(world) {
                chunks.backing_up = held;
            }
        }
    }

    pub(crate) fn backup_done(&mut self, by: Option<&Source>, done: Result<String, String>) {
        let backups = &mut self.health.backups;
        backups.ended += 1;
        backups.last = Some(done.clone());
        // A new one came and old ones may have gone.
        backups.names = None;
        self.notify(Notice::BackupEnded(done.clone()));
        match done {
            Ok(name) => {
                let said = format!("Made the backup {name}");
                if let Some(by) = by {
                    self.success(by, &said);
                } else {
                    tracing::info!(target: "orewyn::console", "{said}");
                }
            }
            Err(why) => {
                tracing::error!(exception.message = %why, "a backup failed");
                if let Some(by) = by {
                    self.reply(by, &format!("The backup failed: {why}"));
                }
            }
        }
    }
}
