//! The advancements of the players: the catalogue of data packs and plugins, each player's
//! progress and its file ([ADR-0285](../../../docs/adr/ADR-0285-the-kernel-reports-deeds.md)).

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
use crate::model::item::ItemData;
use crate::model::{AdvancementBook, Advancements, ListedAdvancement, PlayerAdvancements};
use crate::vanilla::progress::Progress;
use crate::vanilla::progress::catalogue::Source;
pub(in crate::instance) use files::{AdvancementFiles, Text};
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

struct Book(Arc<Shared>);

impl std::fmt::Debug for Book {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Advancements")
    }
}

impl AdvancementBook for Book {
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

impl Advancements for Book {
    fn coming(&self, uuid: Uuid) {
        if let Some(files) = &self.0.files {
            files.coming(uuid);
        }
    }

    fn not_coming(&self, uuid: Uuid) {
        if let Some(files) = &self.0.files {
            files.not_coming(uuid);
        }
    }

    fn flush(&self) {
        if let Some(files) = &self.0.files {
            files.flush();
        }
    }

    fn retry(&self) {
        if let Some(files) = &self.0.files {
            files.retry();
        }
    }

    fn take_failures(&self) -> u64 {
        self.0.files.as_ref().map_or(0, |f| f.take_failures())
    }

    fn unwritten(&self) -> Vec<Uuid> {
        let files = self.0.files.as_ref();
        files.map(|f| f.unwritten()).unwrap_or_default()
    }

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
        content: &orewyn_datapack::Content,
    ) -> Result<impl FnOnce() + use<>, String> {
        let shared = Arc::clone(&self.0);
        let source = source(&shared.items, content);
        // A source that makes no catalogue keeps the old one.
        source.catalogue([]).map_err(|e| e.to_string())?;
        Ok(move || shared.book.replace(source))
    }
}

/// The advancements of an instance; `None` when they cannot be built. A game instance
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
    let Some(Book(shared)) = load(items, biomes, files, content, clock) else {
        return (None, None);
    };
    let reload = Reload(Arc::clone(&shared));
    (Some(Arc::new(Book(shared))), Some(reload))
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
    let Book(shared) = load(items, biomes, files, content, clock)?;
    let mut shared = Arc::into_inner(shared)?;
    shared.memory = Some(Mutex::default());
    Some(Arc::new(Book(Arc::new(shared))))
}

/// The advancements of the packs of `content`.
fn source(items: &Arc<ItemData>, content: &orewyn_datapack::Content) -> Source {
    let source = Source::new(&content.tags);
    packs::over(source, items, &content.advancements)
}

fn load(
    items: &Arc<ItemData>,
    biomes: BiomeRegistry,
    files: Option<Box<dyn AdvancementFiles>>,
    content: &orewyn_datapack::Content,
    clock: Arc<dyn Clock>,
) -> Option<Book> {
    let source = source(items, content);
    let book = match book::Book::new(source, Arc::clone(items)) {
        Ok(book) => book,
        Err(e) => {
            tracing::warn!(exception.message = %e, "no advancements");
            return None;
        }
    };
    Some(Book(Arc::new(Shared {
        book,
        items: Arc::clone(items),
        biomes,
        files,
        memory: None,
        clock,
    })))
}
