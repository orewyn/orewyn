//! The player files, read and written beside the ticks
//! ([ADR-3940](../../../../../docs/adr/ADR-3940-players-are-saved-beside-the-ticks.md)).
//!
//! What a tick asks to keep is answered at once from then on, so a player who comes back
//! gets that and never what the files held before.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use uuid::Uuid;

use crate::instance::beside::Beside;
use crate::model::statistics::Statistics;
use crate::model::{AwayEdit, PlayerStore, SavedPlayer};

/// What a load found.
type Loaded = Result<Option<SavedPlayer>, String>;

/// One kind of work on the files of one player. A failed save is tried again before the
/// values, which need the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Load,
    Save,
    Values,
    /// A change of a player who is away, each with its own number.
    Away(u64),
}

enum Work {
    Load(Arc<OnceLock<Loaded>>),
    Save(Box<SavedPlayer>),
    Values(Vec<u8>),
    Away(Mutex<Option<AwayEdit>>),
}

type Queue = Beside<(Uuid, Part), Work>;

mod away;

use away::change_away;

/// A store whose writes return at once and happen on a thread of their own, in order.
pub(super) struct Queued {
    inner: Arc<dyn PlayerStore>,
    queue: Queue,
    /// The loads that were asked for ahead of a join.
    coming: Mutex<BTreeMap<Uuid, Arc<OnceLock<Loaded>>>>,
    /// The number of the newest change that was asked for each player who is away.
    away: Mutex<BTreeMap<Uuid, u64>>,
    asked: AtomicU64,
}

fn work(
    inner: &dyn PlayerStore,
    unsaved: &Mutex<BTreeSet<Uuid>>,
    uuid: Uuid,
    work: &Work,
) -> Result<(), String> {
    let (done, what) = match work {
        Work::Load(slot) => {
            let _ = slot.set(inner.load(uuid));
            return Ok(());
        }
        Work::Save(player) => {
            let saved = inner.save(uuid, player);
            let mut unsaved = lock(unsaved);
            if saved.is_ok() {
                unsaved.remove(&uuid);
            } else {
                unsaved.insert(uuid);
            }
            (saved, "cannot save the player data")
        }
        Work::Away(edit) => {
            let edit = lock(edit).take();
            if let Some(edit) = edit {
                change_away(inner, unsaved, uuid, edit);
            }
            return Ok(());
        }
        Work::Values(values) => (
            inner.set_plugin_data(uuid, values),
            "cannot save what plugins stored on a player",
        ),
    };
    done.inspect_err(|e| tracing::error!(user.id = %uuid, exception.message = %e, "{what}"))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Queued {
    pub(super) fn start(inner: Arc<dyn PlayerStore>) -> io::Result<Self> {
        let theirs = Arc::clone(&inner);
        let unsaved = Arc::<Mutex<BTreeSet<Uuid>>>::default();
        let failed = Arc::clone(&unsaved);
        let queue = Beside::start(
            "orewyn-player-files",
            Box::new(move |&(uuid, _): &(Uuid, Part), w: &Work| {
                work(theirs.as_ref(), &failed, uuid, w)
            }),
        )?;
        Ok(Self {
            inner,
            queue,
            coming: Mutex::default(),
            away: Mutex::default(),
            asked: AtomicU64::new(0),
        })
    }

    fn coming_loads(&self) -> MutexGuard<'_, BTreeMap<Uuid, Arc<OnceLock<Loaded>>>> {
        lock(&self.coming)
    }

    /// The player as the last save that is not written yet has it.
    fn unwritten_player(&self, uuid: Uuid) -> Option<SavedPlayer> {
        match self.queue.pending(&(uuid, Part::Save)).as_deref() {
            Some(Work::Save(player)) => Some((**player).clone()),
            _ => None,
        }
    }

    /// Waits until the files of the player are as asked, or a write of them failed.
    fn settle(&self, uuid: Uuid) {
        self.queue.wait(&(uuid, Part::Save));
        self.queue.wait(&(uuid, Part::Values));
    }
}

impl PlayerStore for Queued {
    fn coming(&self, uuid: Uuid) {
        if self.queue.pending(&(uuid, Part::Save)).is_none() && !self.changing(uuid) {
            let slot = Arc::new(OnceLock::new());
            self.coming_loads().insert(uuid, Arc::clone(&slot));
            self.queue.put_first((uuid, Part::Load), Work::Load(slot));
        }
    }

    fn not_coming(&self, uuid: Uuid) {
        self.coming_loads().remove(&uuid);
    }

    fn load(&self, uuid: Uuid) -> Loaded {
        self.settle_away(uuid);
        let ahead = self.coming_loads().remove(&uuid);
        if let Some(player) = self.unwritten_player(uuid) {
            return Ok(Some(player));
        }
        if let Some(slot) = ahead {
            self.queue.wait(&(uuid, Part::Load));
            if let Some(loaded) = slot.get() {
                return loaded.clone();
            }
        }
        self.inner.load(uuid)
    }

    fn statistics(&self, uuid: Uuid) -> Statistics {
        let unwritten = self.unwritten_player(uuid).map(|p| p.statistics);
        unwritten.unwrap_or_else(|| self.inner.statistics(uuid))
    }

    fn save(&self, uuid: Uuid, player: &SavedPlayer) -> Result<(), String> {
        self.coming_loads().remove(&uuid);
        let work = Work::Save(Box::new(player.clone()));
        self.queue.put((uuid, Part::Save), work);
        Ok(())
    }

    fn left(&self, uuid: Uuid) {
        self.inner.left(uuid);
    }

    // ponytail: reads the file on the tick for a player whose values are all written.
    // Upgrade path: keep the values of online players in memory.
    fn plugin_data(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        if let Some(Work::Values(values)) = self.queue.pending(&(uuid, Part::Values)).as_deref() {
            return Ok(Some(values.clone()));
        }
        // A save keeps the values, so one that waits changes nothing here.
        let new = self.queue.pending(&(uuid, Part::Save)).is_some();
        let read = self.inner.plugin_data(uuid)?;
        Ok(read.or_else(|| new.then(Vec::new)))
    }

    fn set_plugin_data(&self, uuid: Uuid, data: &[u8]) -> Result<(), String> {
        let work = Work::Values(data.to_vec());
        self.queue.put((uuid, Part::Values), work);
        Ok(())
    }

    fn stored_nbt(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        self.settle(uuid);
        self.inner.stored_nbt(uuid)
    }

    fn edit_away(&self, uuid: Uuid, edit: AwayEdit) -> Result<(), String> {
        self.change(uuid, edit);
        Ok(())
    }

    fn nbt(&self, uuid: Uuid, player: &SavedPlayer) -> Result<Vec<u8>, String> {
        self.settle(uuid);
        self.inner.nbt(uuid, player)
    }

    fn read_nbt(&self, uuid: Uuid, nbt: &[u8]) -> Result<SavedPlayer, String> {
        self.settle(uuid);
        self.inner.read_nbt(uuid, nbt)
    }

    fn set_nbt(&self, uuid: Uuid, nbt: &[u8]) -> Result<SavedPlayer, String> {
        self.settle(uuid);
        self.coming_loads().remove(&uuid);
        self.inner.set_nbt(uuid, nbt)
    }

    fn flush(&self) {
        self.queue.flush();
    }

    fn retry(&self) {
        self.queue.retry();
    }

    fn take_failures(&self) -> u64 {
        self.queue.take_failures()
    }

    fn unwritten(&self) -> Vec<Uuid> {
        let failed = self.queue.failed();
        let players: BTreeSet<Uuid> = failed.into_iter().map(|(uuid, _)| uuid).collect();
        players.into_iter().collect()
    }
}

#[cfg(test)]
mod tests;
