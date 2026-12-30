//! The advancements of the players: vanilla's catalogue, each player's progress and
//! its file ([ADR-0285](../../../docs/adr/ADR-0285-the-kernel-reports-deeds.md)).

mod book;
#[cfg(test)]
mod book_tests;
mod checks;
mod facts;
mod files;
mod packs;
mod player;
mod screen;
#[cfg(test)]
mod tests;

use crate::clock::{Clock, SystemClock};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_shared::world::BiomeRegistry;
use uuid::Uuid;

use crate::config::Config;
use crate::instance::prepared;
use crate::model::item::ItemData;
use crate::model::{AdvancementBook, Advancements, ListedAdvancement, PlayerAdvancements};
use crate::plugin::{Part, Parts};
use crate::vanilla::progress::Progress;
use crate::vanilla::progress::catalogue::{Files, Source};
use crate::version::VERSION_NAME;
pub(in crate::instance) use files::AdvancementFiles;
use player::Player;

struct Shared {
    book: book::Book,
    items: Arc<ItemData>,
    biomes: BiomeRegistry,
    /// Where the files of the players are, if they are kept.
    files: Option<Box<dyn AdvancementFiles>>,
    /// What a replay saves instead of writing it, so that a player who comes back has it.
    memory: Option<Mutex<BTreeMap<Uuid, String>>>,
    clock: Arc<dyn Clock>,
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

    fn all(&self) -> Vec<ListedAdvancement> {
        self.0.book.all()
    }
}

impl Advancements for Vanilla {
    fn join(&self, uuid: Uuid) -> Option<Box<dyn PlayerAdvancements>> {
        let shared = Arc::clone(&self.0);
        let kept = shared.memory.as_ref().and_then(|m| {
            let memory = m.lock().unwrap_or_else(PoisonError::into_inner);
            memory.get(&uuid).cloned()
        });
        let files = shared.files.as_ref().filter(|_| kept.is_none());
        let text = match files.map(|f| f.read(uuid)) {
            None => kept,
            Some(Ok(text)) => text,
            Some(Err(e)) => {
                tracing::error!(
                    user.id = %uuid,
                    exception.message = %e,
                    "cannot read the advancements"
                );
                return None;
            }
        };
        let (version, catalogue) = shared.book.current();
        let progress = match text.map(|t| Progress::from_json(&catalogue, &t)) {
            None => Progress::new(&catalogue),
            Some(Ok(progress)) => progress,
            // Nothing is saved over a file that cannot be read.
            Some(Err(e)) => {
                tracing::error!(
                    user.id = %uuid,
                    exception.message = %e,
                    "cannot read the advancements"
                );
                return None;
            }
        };
        Some(Box::new(Player {
            shared,
            uuid,
            progress,
            catalogue,
            version,
            frozen: None,
        }))
    }
}

/// What a reload of the data packs needs of the advancements that run.
pub(crate) struct Reload(Arc<Shared>);

impl Reload {
    /// Reads the advancements of `content`, and gives what switches the book to them.
    pub(crate) fn prepare(
        &self,
        config: &Config,
        content: &orewyn_datapack::Content,
    ) -> Result<impl FnOnce() + use<>, String> {
        let shared = Arc::clone(&self.0);
        let source = source(config, &shared.items, content).map_err(|e| e.to_string())?;
        // A source that makes no catalogue keeps the old one.
        source.catalogue([]).map_err(|e| e.to_string())?;
        Ok(move || shared.book.replace(source))
    }
}

/// The advancements of an instance; `None` when the data has none. A game instance
/// of a cluster keeps them with the players it holds.
pub(crate) fn of(
    config: &Config,
    items: &Arc<ItemData>,
    biomes: BiomeRegistry,
    shared: Option<&crate::instance::cluster::PlayerHolds>,
    content: &orewyn_datapack::Content,
    clock: Arc<dyn Clock>,
) -> (Option<Arc<dyn Advancements>>, Option<Reload>) {
    let files = match shared {
        Some(holds) => {
            let holds: Box<dyn AdvancementFiles> = Box::new(holds.clone());
            Some(holds)
        }
        None => files::local(config),
    };
    let Some(Vanilla(shared)) = load(config, items, biomes, files, content, clock) else {
        return (None, None);
    };
    let reload = Reload(Arc::clone(&shared));
    (Some(Arc::new(Vanilla(shared))), Some(reload))
}

/// The advancements of a replay: it reads the saved files and writes none.
pub(crate) fn replayed(
    config: &Config,
    items: &Arc<ItemData>,
    biomes: BiomeRegistry,
    content: &orewyn_datapack::Content,
) -> Option<Arc<dyn Advancements>> {
    // A replay writes no file, so the time that it gives a grant is not kept.
    let files = files::local(config);
    let clock = Arc::new(SystemClock);
    let Vanilla(shared) = load(config, items, biomes, files, content, clock)?;
    let mut shared = Arc::into_inner(shared)?;
    shared.memory = Some(Mutex::default());
    Some(Arc::new(Vanilla(Arc::new(shared))))
}

/// The advancements of vanilla and the packs of `content`.
fn source(
    config: &Config,
    items: &Arc<ItemData>,
    content: &orewyn_datapack::Content,
) -> anyhow::Result<Source> {
    let parts = Parts::of(&config.plugins.toggles).unwrap_or_default();
    let files = prepared::keep(&config.data_dir, &prepared::ADVANCEMENTS, || {
        Ok(Files::read(&config.data_dir.join(VERSION_NAME))?)
    })?;
    let source = Source::new(files, &content.tags);
    Ok(source.map(|s| {
        let s = if parts.on(Part::Advancements) {
            s
        } else {
            s.without_vanilla()
        };
        packs::over(s, items, &content.advancements)
    })?)
}

fn load(
    config: &Config,
    items: &Arc<ItemData>,
    biomes: BiomeRegistry,
    files: Option<Box<dyn AdvancementFiles>>,
    content: &orewyn_datapack::Content,
    clock: Arc<dyn Clock>,
) -> Option<Vanilla> {
    let source = source(config, items, content);
    let book = match source.and_then(|s| Ok(book::Book::new(s, Arc::clone(items))?)) {
        Ok(book) => book,
        Err(e) => {
            tracing::warn!(exception.message = %e, "no advancements");
            return None;
        }
    };
    Some(Vanilla(Arc::new(Shared {
        book,
        items: Arc::clone(items),
        biomes,
        files,
        memory: None,
        clock,
    })))
}
