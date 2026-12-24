//! The advancements of the players: vanilla's catalogue, each player's progress and
//! its file ([ADR i0252](../../../docs/adr/i0252-the-kernel-reports-deeds.md)).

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
    AdvancementFrame, AdvancementScreen, Advancements, Announcement, Deed, Doer, Earned,
    PlayerAdvancements,
};
use crate::storage::anvil::WorldFolder;
use crate::vanilla::progress::catalogue::{AdvIdx, Frame};
use crate::vanilla::progress::predicate::NoExternal;
use crate::vanilla::progress::{Catalogue, Progress, Timestamp};
use crate::version::VERSION_NAME;

struct Shared {
    catalogue: Catalogue,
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
        let progress = match text.map(|t| Progress::from_json(&shared.catalogue, &t)) {
            None => Progress::new(&shared.catalogue),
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
    // ponytail: loot and function rewards are not given; no vanilla advancement has
    // one. Upgrade path: roll the tables and run the function with plugin-added
    // advancements.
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
    })
}

impl PlayerAdvancements for Player {
    fn happen(&mut self, doer: &Doer, deed: &Deed) -> Vec<Earned> {
        let catalogue = &self.shared.catalogue;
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
        let update = self.progress.take_update(&self.shared.catalogue)?;
        let items = &self.shared.items.table;
        Some(screen::screen(&self.shared.catalogue, items, update))
    }

    fn save(&self) -> Result<(), String> {
        let shared = &self.shared;
        let json = || self.progress.to_json(&shared.catalogue);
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
    let catalogue = match Catalogue::load(&config.data_dir.join(VERSION_NAME)) {
        Ok(catalogue) => catalogue,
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
        catalogue,
        items: Arc::clone(items),
        biomes,
        folder: world.map(|w| WorldFolder::new(&w.path)),
        read_only: world.is_some_and(|w| w.read_only),
        memory: None,
    })))
}
