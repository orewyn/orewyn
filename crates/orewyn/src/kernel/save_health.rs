//! Failing saves and a nearly full disk: operators are warned, the metrics count, and a stop
//! says what was not saved
//! ([ADR-0332](../../../../docs/adr/ADR-0332-warn-operators-of-failing-saves-and-a-full-disk.md)).

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::model::PlayerCommand;
use uuid::Uuid;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;

/// Vanilla warns below this.
const LOW_DISK: u64 = 64 * 1024 * 1024;
/// Ticks between two looks at the free space.
const CHECK_EVERY: u64 = 100;
/// The fewest ticks between two warnings.
const WARN_EVERY: u64 = 1200;
/// The operator level that hears the warning, as in vanilla.
const ADMIN_LEVEL: u8 = 3;

/// What the metrics and a stop read about saves.
#[derive(Debug, Default)]
pub struct SaveStats {
    failures: AtomicU64,
    usable: Mutex<Option<u64>>,
    unsaved: Mutex<Vec<String>>,
}

impl SaveStats {
    /// Saves that failed so far.
    #[must_use]
    pub fn failures(&self) -> u64 {
        self.failures.load(Ordering::Relaxed)
    }

    /// The usable space of the fullest disk of the saved worlds, at the last look.
    #[must_use]
    pub fn usable_space(&self) -> Option<u64> {
        self.usable.lock().ok().and_then(|u| *u)
    }

    /// What the stop could not save. Empty before the kernel has stopped.
    #[must_use]
    pub fn unsaved(&self) -> Vec<String> {
        self.unsaved.lock().map(|u| u.clone()).unwrap_or_default()
    }
}

/// What the kernel remembers about saves.
#[derive(Default)]
pub(crate) struct SaveHealth {
    /// The backup that is asked for or running.
    pub(crate) backups: crate::kernel::backup::Backups,
    /// Something went wrong since the last warning.
    trouble: bool,
    warned_at: Option<u64>,
    low: bool,
    /// Players whose last save failed.
    pub(crate) players: BTreeSet<Uuid>,
}

impl State {
    pub(crate) fn save_failed(&mut self, count: u64) {
        if count > 0 {
            self.stats
                .saves
                .failures
                .fetch_add(count, Ordering::Relaxed);
            self.health.trouble = true;
        }
    }

    /// Each tick: counts what failed, looks at the free space now and then, and warns.
    pub(crate) fn watch_saves(&mut self) {
        let failed = self
            .chunks
            .values_mut()
            .map(WorldChunks::take_save_failures)
            .sum();
        self.save_failed(failed);
        if self.tick == 1 || self.tick.is_multiple_of(CHECK_EVERY) {
            self.check_disk();
        }
        self.warn_operators();
    }

    fn check_disk(&mut self) {
        let usable = self
            .chunks
            .values()
            .filter_map(WorldChunks::usable_space)
            .min();
        if let Ok(mut u) = self.stats.saves.usable.lock() {
            *u = usable;
        }
        let low = usable.is_some_and(|u| u < LOW_DISK);
        if low && !self.health.low {
            tracing::warn!("Low disk space! Might not be able to save the world.");
        }
        self.health.low = low;
        self.health.trouble |= low;
    }

    /// Sends vanilla's warning to the operators. With none online, it waits for one.
    fn warn_operators(&mut self) {
        let soon = |at| self.tick < at + WARN_EVERY;
        if !self.health.trouble || self.health.warned_at.is_some_and(soon) {
            return;
        }
        let admins: Vec<_> = self
            .players
            .values()
            .copied()
            .filter(|&e| {
                let client = self.worlds.client_of(e);
                client.is_some_and(|c| c.operator >= ADMIN_LEVEL)
            })
            .collect();
        for &admin in &admins {
            // Left out of replay records: the disk is not in them.
            self.send_unrecorded(admin, PlayerCommand::LowDiskSpace);
        }
        if !admins.is_empty() {
            self.health.trouble = false;
            self.health.warned_at = Some(self.tick);
        }
    }

    /// What storage does not have. `other` names what failed besides chunks and players.
    pub(crate) fn unsaved(&self, other: Vec<String>) -> Vec<String> {
        let mut unsaved: Vec<String> = self
            .chunks
            .iter()
            .filter_map(|(world, c)| match c.unsaved() {
                0 => None,
                n => Some(format!("{n} chunks of world {world}")),
            })
            .collect();
        let players = self.health.players.iter();
        unsaved.extend(players.map(|uuid| format!("the data of player {uuid}")));
        unsaved.extend(other);
        unsaved
    }

    /// Records and logs what the stop could not save.
    pub(crate) fn report_unsaved(&mut self, other: Vec<String>) {
        let unsaved = self.unsaved(other);
        if !unsaved.is_empty() {
            tracing::error!("not saved: {}", unsaved.join(", "));
        }
        if let Ok(mut u) = self.stats.saves.unsaved.lock() {
            *u = unsaved;
        }
    }
}
