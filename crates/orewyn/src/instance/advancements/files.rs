//! Where the advancement files of the players are.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use uuid::Uuid;

use crate::config::Config;
use crate::instance::beside::Beside;
use crate::storage::anvil::WorldFolder;

/// What makes the text of a file, where it is written.
pub(in crate::instance) type Text = Box<dyn Fn() -> String + Send + Sync>;

/// A file as a read found it.
type Read = Result<Option<String>, String>;

/// The advancement file of each player, as text.
pub(in crate::instance) trait AdvancementFiles: Send + Sync {
    /// The file of a player, or `None` for one without.
    ///
    /// # Errors
    ///
    /// The file exists but cannot be read.
    fn read(&self, uuid: Uuid) -> Read;

    /// Keeps the file of a player.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    fn write(&self, uuid: Uuid, json: Text) -> Result<(), String>;

    /// As [`crate::model::PlayerStore::coming`].
    fn coming(&self, _uuid: Uuid) {}

    /// As [`crate::model::PlayerStore::not_coming`].
    fn not_coming(&self, _uuid: Uuid) {}

    /// As [`crate::model::PlayerStore::flush`].
    fn flush(&self) {}

    /// As [`crate::model::PlayerStore::retry`].
    fn retry(&self) {}

    /// As [`crate::model::PlayerStore::take_failures`].
    fn take_failures(&self) -> u64 {
        0
    }

    /// As [`crate::model::PlayerStore::unwritten`].
    fn unwritten(&self) -> Vec<Uuid> {
        Vec::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Load,
    Save,
}

enum Work {
    Load(Arc<OnceLock<Read>>),
    Save(Text),
}

/// The files of a folder, read ahead of a join and written beside the ticks.
struct Local {
    folder: WorldFolder,
    read_only: bool,
    queue: Beside<(Uuid, Part), Work>,
    coming: Mutex<BTreeMap<Uuid, Arc<OnceLock<Read>>>>,
}

fn read(folder: &WorldFolder, uuid: Uuid) -> Read {
    let text = folder.read_advancements(uuid);
    text.map_err(|e| e.to_string())
}

fn work(folder: &WorldFolder, uuid: Uuid, work: &Work) -> Result<(), String> {
    match work {
        Work::Load(slot) => {
            let _ = slot.set(read(folder, uuid));
            Ok(())
        }
        Work::Save(json) => {
            let kept = folder.write_advancements(uuid, &json());
            kept.map_err(|e| e.to_string()).inspect_err(|e| {
                tracing::error!(user.id = %uuid, exception.message = %e, "cannot save the player data");
            })
        }
    }
}

impl Local {
    fn coming_reads(&self) -> MutexGuard<'_, BTreeMap<Uuid, Arc<OnceLock<Read>>>> {
        self.coming.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The text of the last save that is not written yet.
    fn unwritten_text(&self, uuid: Uuid) -> Option<String> {
        match self.queue.pending(&(uuid, Part::Save)).as_deref() {
            Some(Work::Save(json)) => Some(json()),
            _ => None,
        }
    }
}

impl AdvancementFiles for Local {
    fn read(&self, uuid: Uuid) -> Read {
        let ahead = self.coming_reads().remove(&uuid);
        if let Some(text) = self.unwritten_text(uuid) {
            return Ok(Some(text));
        }
        if let Some(slot) = ahead {
            self.queue.wait(&(uuid, Part::Load));
            if let Some(found) = slot.get() {
                return found.clone();
            }
        }
        read(&self.folder, uuid)
    }

    fn write(&self, uuid: Uuid, json: Text) -> Result<(), String> {
        if !self.read_only {
            self.coming_reads().remove(&uuid);
            self.queue.put((uuid, Part::Save), Work::Save(json));
        }
        Ok(())
    }

    fn coming(&self, uuid: Uuid) {
        if self.queue.pending(&(uuid, Part::Save)).is_none() {
            let slot = Arc::new(OnceLock::new());
            self.coming_reads().insert(uuid, Arc::clone(&slot));
            self.queue.put_first((uuid, Part::Load), Work::Load(slot));
        }
    }

    fn not_coming(&self, uuid: Uuid) {
        self.coming_reads().remove(&uuid);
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
        self.queue.failed().into_iter().map(|(u, _)| u).collect()
    }
}

/// The files in the folder of the default world, if it keeps players.
pub(super) fn local(config: &Config) -> Option<Box<dyn AdvancementFiles>> {
    let world = crate::instance::player_store::saved_world(config)?;
    let folder = WorldFolder::new(&world.path);
    let theirs = folder.clone();
    let queue = Beside::start(
        "orewyn-advancement-files",
        Box::new(move |&(uuid, _): &(Uuid, Part), w: &Work| work(&theirs, uuid, w)),
    );
    let queue = queue
        .inspect_err(|e| tracing::error!(exception.message = %e, "no advancement files"))
        .ok()?;
    Some(Box::new(Local {
        folder,
        read_only: world.read_only,
        queue,
        coming: Mutex::default(),
    }))
}
