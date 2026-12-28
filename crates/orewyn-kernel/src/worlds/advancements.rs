//! The advancements and statistics, as the plugin host reaches them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

use super::{Sender, Worlds};
use crate::model::statistics::{StatIds, Statistics};
use crate::model::{AdvancementBook, AdvancementReads, ListedAdvancement};
use orewyn_contracts::contracts::Handle;

/// What the instance has of players' progress, given as the worlds are made.
#[derive(Debug, Default)]
pub(super) struct Progress {
    book: RwLock<Option<Arc<dyn AdvancementBook>>>,
    statistics: OnceLock<Arc<StatIds>>,
    /// Whether a plugin imports `host:progress/read`: nothing is copied for views before.
    wanted: AtomicBool,
}

/// One player's progress as a view holds it.
#[derive(Clone)]
pub struct Progressed {
    pub statistics: Statistics,
    pub advancements: Option<Arc<dyn AdvancementReads>>,
}

impl std::fmt::Debug for Progressed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Progressed")
    }
}

impl Worlds {
    /// Gives the advancements that `host:advancements` adds to.
    pub fn set_advancement_book(&self, book: Arc<dyn AdvancementBook>) {
        if let Ok(mut held) = self.progress.book.write() {
            *held = Some(book);
        }
    }

    /// The advancements, when this instance has them.
    #[must_use]
    pub fn advancement_book(&self) -> Option<Arc<dyn AdvancementBook>> {
        self.progress.book.read().ok().and_then(|a| a.clone())
    }

    /// Gives the statistics that `host:progress` names.
    pub fn set_statistic_ids(&self, ids: Arc<StatIds>) {
        // Given once, as the worlds are made.
        let _ = self.progress.statistics.set(ids);
    }

    /// The statistics that there are, when this instance knows them.
    #[must_use]
    pub fn statistic_ids(&self) -> Option<Arc<StatIds>> {
        self.progress.statistics.get().cloned()
    }

    /// Says that a plugin reads progress, so that views hold it from the next one on.
    pub fn want_progress(&self) {
        self.progress.wanted.store(true, Ordering::Relaxed);
    }

    /// The progress of a player as it was last published; `None` before a plugin asked for
    /// progress.
    pub fn progress_of(&self, player: Handle) -> Option<Progressed> {
        let player = self.handles().resolve(player)?;
        self.progressed.read().ok()?.get(&player).cloned()
    }

    /// Copies what changed of the players' progress, for the next view. The tick changes it
    /// behind a lock of each player, so a view cannot share it.
    ///
    /// `ponytail:` looks at every player at each publication; upgrade path: the tick names
    /// the players whose progress changed.
    pub(super) fn publish_progress(&self) {
        if !self.progress.wanted.load(Ordering::Relaxed) {
            return;
        }
        let held = self.progressed.share();
        let mut changed = false;
        let mut now = imbl::OrdMap::new();
        let Ok(dir) = self.dir.read() else { return };
        for (&player, row) in &dir.player_client {
            let last = held.get(&player);
            let advancements = row.advancements.as_ref().map(|a| a.lock().frozen());
            let statistics = row.statistics.lock();
            let same = last.filter(|l| {
                statistics.unchanged_since(&l.statistics)
                    && match (&l.advancements, &advancements) {
                        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                        (a, b) => a.is_none() && b.is_none(),
                    }
            });
            changed |= same.is_none();
            let entry = same.cloned().unwrap_or_else(|| Progressed {
                statistics: statistics.frozen(),
                advancements,
            });
            now.insert(player, entry);
        }
        if (changed || now.len() != held.len())
            && let Ok(mut table) = self.progressed.write()
        {
            *table = now;
        }
    }

    /// Every advancement that the instance awards.
    ///
    /// # Errors
    ///
    /// The instance has no advancements.
    pub fn advancements(&self) -> Result<Vec<ListedAdvancement>, String> {
        let book = self.advancement_book();
        Ok(book.ok_or("this instance has no advancements")?.all())
    }

    /// Adds an advancement of the calling plugin.
    ///
    /// # Errors
    ///
    /// The instance has no advancements, or this one is not one it can award.
    pub fn add_advancement(&self, by: &Sender<'_>, id: &str, json: &str) -> Result<(), String> {
        let book = self.advancement_book();
        let book = book.ok_or("this instance has no advancements")?;
        book.add(by.plugin, id, json)
    }
}
