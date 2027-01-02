//! The advancements and statistics, as the plugin host reaches them.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, RwLock};

use super::clients::Changes;
use super::mark::Mark;
use super::{ClientRow, Sender, Worlds};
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
    /// Whether the next publication looks at every player: progress was just asked for.
    all: AtomicBool,
    /// The players that the next publication looks at.
    pub(super) changes: Arc<Changes>,
    mark: Mark,
}

impl Progress {
    /// Marks `mark` at each change of a player's progress.
    pub(super) fn marking(mark: &Mark) -> Self {
        Self {
            changes: Arc::new(Changes::marking(mark)),
            mark: mark.clone(),
            ..Self::default()
        }
    }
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
        if !self.progress.wanted.swap(true, Ordering::AcqRel) {
            self.progress.all.store(true, Ordering::Release);
            self.progress.mark.set();
        }
    }

    /// The progress of a player as it was last published; `None` before a plugin asked for
    /// progress.
    pub fn progress_of(&self, player: Handle) -> Option<Progressed> {
        let player = self.handles().resolve(player)?;
        self.progressed.read().ok()?.get(&player).cloned()
    }

    /// Copies what changed of the players' progress, for the next view. The tick changes it
    /// behind a lock of each player, so a view cannot share it. It looks only at the players
    /// that a change named.
    pub(super) fn publish_progress(&self) {
        let mut players = self.progress.changes.take();
        if !self.progress.wanted.load(Ordering::Acquire) {
            return;
        }
        let Ok(dir) = self.dir.read() else { return };
        if self.progress.all.swap(false, Ordering::AcqRel) {
            players.extend(dir.player_client.keys().copied());
        }
        let held = self.progressed.share();
        let mut now = None;
        for player in players {
            let last = held.get(&player);
            match dir.player_client.get(&player) {
                Some(row) => {
                    if let Some(next) = progressed(row, last) {
                        now.get_or_insert_with(|| (*held).clone())
                            .insert(player, next);
                    }
                }
                None if last.is_some() => {
                    now.get_or_insert_with(|| (*held).clone()).remove(&player);
                }
                None => {}
            }
        }
        if let Some(now) = now {
            self.progressed.set(now);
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

/// The progress of a row, when it is not what `last` holds.
fn progressed(row: &ClientRow, last: Option<&Progressed>) -> Option<Progressed> {
    let advancements = row
        .advancements
        .as_ref()
        .map(|a| a.lock().publication().frozen());
    let mut statistics = row.statistics.lock();
    let statistics = statistics.publication();
    let same = last.is_some_and(|l| {
        statistics.unchanged_since(&l.statistics)
            && match (&l.advancements, &advancements) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            }
    });
    (!same).then(|| Progressed {
        statistics: statistics.frozen(),
        advancements,
    })
}
