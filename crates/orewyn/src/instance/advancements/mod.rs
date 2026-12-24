//! The advancements of the players: vanilla's catalogue, each player's progress and
//! its file ([ADR i0252](../../../docs/adr/i0252-the-kernel-reports-deeds.md)).

mod book;
mod checks;
mod facts;
mod screen;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use orewyn_shared::world::BiomeRegistry;
use uuid::Uuid;

use crate::config::Config;
use crate::model::item::ItemData;
use crate::model::{
    AdvancementBook, AdvancementFrame, AdvancementScreen, Advancements, Announcement, Deed, Doer,
    Earned, PlayerAdvancements,
};
use crate::storage::anvil::WorldFolder;
use crate::vanilla::progress::catalogue::{AdvIdx, Frame, Source};
use crate::vanilla::progress::predicate::NoExternal;
use crate::vanilla::progress::{Catalogue, Progress, Timestamp};
use crate::version::VERSION_NAME;

struct Shared {
    book: book::Book,
    items: Arc<ItemData>,
    biomes: BiomeRegistry,
    /// The folder of the default world, if it keeps players.
    folder: Option<WorldFolder>,
    read_only: bool,
    /// What a replay saves instead of writing it, so that a player who comes back has it.
    memory: Option<Mutex<BTreeMap<Uuid, String>>>,
}

struct Vanilla(Arc<Shared>);

struct Player {
    shared: Arc<Shared>,
    uuid: Uuid,
    progress: Progress,
    /// What `progress` was made from, and its version.
    catalogue: Arc<Catalogue>,
    version: u64,
}

impl Player {
    /// Only [`PlayerAdvancements::screen`] does this, once a tick after the plugins have run:
    /// after a reload forgot a plugin's advancements, they have added them again by then.
    ///
    /// Moves the progress to the catalogue that there is now. What the old one had and the
    /// new one does not is kept, as in the player's file.
    fn sync(&mut self) {
        if self.shared.book.version() == self.version {
            return;
        }
        let (version, catalogue) = self.shared.book.current();
        let saved = self.progress.to_json(&self.catalogue);
        match Progress::from_json(&catalogue, &saved) {
            Ok(progress) => {
                self.progress = progress;
                self.catalogue = catalogue;
            }
            Err(e) => tracing::error!(uuid = %self.uuid, "cannot move the advancements: {e}"),
        }
        self.version = version;
    }
}

impl std::fmt::Debug for Vanilla {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Vanilla advancements")
    }
}

impl AdvancementBook for Vanilla {
    fn add(&self, plugin: &str, id: &str, json: &str) -> Result<(), String> {
        self.0.book.add(plugin, id, json)
    }

    fn forget(&self, plugin: &str) {
        self.0.book.forget(plugin);
    }
}

impl Advancements for Vanilla {
    fn join(&self, uuid: Uuid) -> Option<Box<dyn PlayerAdvancements>> {
        let shared = Arc::clone(&self.0);
        let kept = shared.memory.as_ref().and_then(|m| {
            let memory = m.lock().unwrap_or_else(PoisonError::into_inner);
            memory.get(&uuid).cloned()
        });
        let folder = shared.folder.as_ref().filter(|_| kept.is_none());
        let text = match folder.map(|f| f.read_advancements(uuid)) {
            None => kept,
            Some(Ok(text)) => text,
            Some(Err(e)) => {
                tracing::error!(%uuid, "cannot read the advancements: {e}");
                return None;
            }
        };
        let (version, catalogue) = shared.book.current();
        let progress = match text.map(|t| Progress::from_json(&catalogue, &t)) {
            None => Progress::new(&catalogue),
            Some(Ok(progress)) => progress,
            // Nothing is saved over a file that cannot be read.
            Some(Err(e)) => {
                tracing::error!(%uuid, "cannot read the advancements: {e}");
                return None;
            }
        };
        Some(Box::new(Player {
            shared,
            uuid,
            progress,
            catalogue,
            version,
        }))
    }
}

fn now() -> Timestamp {
    let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let seconds = since.map_or(0, |d| d.as_secs());
    Timestamp::utc(i64::try_from(seconds).unwrap_or(i64::MAX))
}

fn earned(catalogue: &Catalogue, advancement: AdvIdx) -> Option<Earned> {
    let a = catalogue.advancement(advancement)?;
    let announced = a.display.as_ref().filter(|d| d.announce_to_chat);
    Some(Earned {
        announcement: announced.map(|d| Announcement {
            frame: match d.frame {
                Frame::Task => AdvancementFrame::Task,
                Frame::Challenge => AdvancementFrame::Challenge,
                Frame::Goal => AdvancementFrame::Goal,
            },
            title: d.title.clone(),
            description: d.description.clone(),
        }),
        experience: u32::try_from(a.rewards.experience).unwrap_or(0),
        recipes: a.rewards.recipes.iter().map(ToString::to_string).collect(),
        loot: a.rewards.loot.iter().map(ToString::to_string).collect(),
        function: a.rewards.function.as_ref().map(ToString::to_string),
    })
}

impl PlayerAdvancements for Player {
    fn happen(&mut self, doer: &Doer, deed: &Deed) -> Vec<Earned> {
        let catalogue = &self.catalogue;
        let mut completed = Vec::new();
        for event in facts::events(&self.shared.biomes, doer, deed) {
            // ponytail: conditions that only loot code could check stay undecided.
            let outcome = self.progress.handle(catalogue, &event, now(), &NoExternal);
            completed.extend(outcome.completed);
        }
        completed
            .into_iter()
            .filter_map(|a| earned(catalogue, a))
            .collect()
    }

    fn screen(&mut self) -> Option<AdvancementScreen> {
        self.sync();
        let update = self.progress.take_update(&self.catalogue)?;
        let items = &self.shared.items.table;
        Some(screen::screen(&self.catalogue, items, update))
    }

    fn save(&self) -> Result<(), String> {
        let shared = &self.shared;
        let json = || self.progress.to_json(&self.catalogue);
        if let Some(memory) = &shared.memory {
            let mut memory = memory.lock().unwrap_or_else(PoisonError::into_inner);
            memory.insert(self.uuid, json());
            return Ok(());
        }
        let folder = shared.folder.as_ref().filter(|_| !shared.read_only);
        folder.map_or(Ok(()), |f| {
            f.write_advancements(self.uuid, &json())
                .map_err(|e| e.to_string())
        })
    }
}

/// The advancements of an instance; `None` when the data has none.
pub(crate) fn of(
    config: &Config,
    items: &Arc<ItemData>,
    biomes: BiomeRegistry,
) -> Option<Arc<dyn Advancements>> {
    Some(Arc::new(load(config, items, biomes)?))
}

/// The advancements of a replay: it reads the saved files and writes none.
pub(crate) fn replayed(
    config: &Config,
    items: &Arc<ItemData>,
    biomes: BiomeRegistry,
) -> Option<Arc<dyn Advancements>> {
    let Vanilla(shared) = load(config, items, biomes)?;
    let mut shared = Arc::into_inner(shared)?;
    shared.memory = Some(Mutex::default());
    Some(Arc::new(Vanilla(Arc::new(shared))))
}

fn load(config: &Config, items: &Arc<ItemData>, biomes: BiomeRegistry) -> Option<Vanilla> {
    let source = Source::load(&config.data_dir.join(VERSION_NAME));
    let book = match source.and_then(|s| book::Book::new(s, Arc::clone(items))) {
        Ok(book) => book,
        Err(e) => {
            tracing::warn!("no advancements: {e}");
            return None;
        }
    };
    let world = config
        .worlds
        .worlds
        .iter()
        .find(|w| w.id == config.worlds.default)
        .filter(|w| {
            let storage = w.storage.as_deref();
            storage
                .and_then(crate::instance::first_party::folder_format)
                .is_some()
        });
    Some(Vanilla(Arc::new(Shared {
        book,
        items: Arc::clone(items),
        biomes,
        folder: world.map(|w| WorldFolder::new(&w.path)),
        read_only: world.is_some_and(|w| w.read_only),
        memory: None,
    })))
}
