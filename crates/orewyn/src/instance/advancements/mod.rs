//! The advancements of the players: vanilla's catalogue, each player's progress and
//! its file ([ADR i0252](../../../docs/adr/i0252-the-kernel-reports-deeds.md)).

mod book;
mod checks;
mod facts;
mod player;
mod screen;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_shared::world::BiomeRegistry;
use uuid::Uuid;

use crate::config::Config;
use crate::model::item::ItemData;
use crate::model::{AdvancementBook, Advancements, PlayerAdvancements};
use crate::storage::anvil::WorldFolder;
use crate::vanilla::progress::Progress;
use crate::vanilla::progress::catalogue::Source;
use crate::version::VERSION_NAME;
use player::Player;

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
