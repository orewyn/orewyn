//! Reads the data packs again for a plugin, beside the ticks
//! ([ADR-2267](../../../docs/adr/ADR-2267-plugins-reload-the-data-packs.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_datapack::{Content, Lists, Packs};
use orewyn_shared::world::{BiomeRegistry, BlockRegistry};

use crate::config::Config;
use crate::instance::tagged::Tagged;
use crate::instance::{advancements, commands, data_packs, facts, functions, item_data, vanilla};
use crate::kernel::DataSet;
use crate::kernel::combat::CombatData;
use crate::kernel::path::PathStates;
use crate::model::item::ItemData;
use crate::plugin::host::{PackFiles, PackReload};
use crate::plugin::{Part, Parts as PluginParts};
use crate::storage::anvil::WorldFolder;
use crate::version::VERSION_NAME;

/// What runs and reads the data packs.
pub(super) struct Parts {
    pub(super) config: Config,
    /// The packs that every reader holds.
    pub(super) packs: Arc<Packs>,
    /// The items of the start, whose recipe edits the next ones keep.
    pub(super) items: Arc<ItemData>,
    pub(super) loot: Arc<crate::vanilla::loot::Book>,
    pub(super) advancements: Option<advancements::Reload>,
    pub(super) files: Arc<PackFiles>,
    pub(super) blocks: Arc<BlockRegistry>,
    pub(super) biomes: BiomeRegistry,
    /// The providers that read tags, as the last reload left them.
    pub(super) tagged: Arc<Mutex<Tagged>>,
    /// The registry files of the plugins, which stay until the instance stops.
    pub(super) plugins: BTreeMap<crate::plugin::PluginId, crate::plugin::host::Declared>,
}

pub(super) struct Reload(Parts);

impl Reload {
    pub(super) fn new(parts: Parts) -> Arc<Self> {
        Arc::new(Self(parts))
    }

    /// The folder of the world that holds the packs.
    fn world(&self) -> Result<PathBuf, String> {
        let world = crate::instance::player_store::saved_world(&self.0.config);
        world
            .map(|w| PathBuf::from(&w.path))
            .ok_or_else(|| "this instance has no saved world, so it has no data packs".to_owned())
    }

    /// What `level.dat` switches on and off.
    fn lists(world: &Path) -> Result<Lists, String> {
        let read = WorldFolder::new(world).read_data_packs();
        read.map_err(|e| format!("level.dat is not read: {e}"))
    }

    /// The choice `enabled` as `level.dat` keeps it: every other pack is switched off.
    fn chosen(world: &Path, enabled: &[String]) -> Result<Lists, String> {
        let all = Packs::available(&world.join("datapacks"));
        let mut seen = BTreeSet::new();
        for id in enabled {
            if !all.contains(id) {
                return Err(format!("there is no data pack `{id}`"));
            }
            if !seen.insert(id) {
                return Err(format!("the data pack `{id}` is named twice"));
            }
        }
        Ok(Lists {
            disabled: all
                .iter()
                .filter(|id| !seen.contains(id))
                .cloned()
                .collect(),
            enabled: enabled.to_vec(),
        })
    }

    fn data(&self, lists: Lists, keep: Option<PathBuf>) -> anyhow::Result<Box<DataSet>> {
        let Parts {
            config,
            items: started,
            ..
        } = &self.0;
        let world = self.world().map_err(anyhow::Error::msg)?;
        let packs = Arc::new(data_packs::open_listed(&world, &lists));
        let blocks = (*self.0.blocks).clone();
        let read = vanilla::read_with(config, blocks, Arc::clone(&packs), &self.0.plugins)?;
        let (registries, content) = (read.registries, read.content);
        let version = config.data_dir.join(VERSION_NAME);
        let items = vanilla::items(&config.data_dir)?;
        let parts = PluginParts::of(&config.plugins.toggles).unwrap_or_default();
        let mut items =
            item_data::load(&config.data_dir, &items, parts.on(Part::Crafting), &content)?;
        // The edits of the plugins stay with the editor of the start.
        if let Some(data) = Arc::get_mut(&mut items) {
            data.edits.clone_from(&started.edits);
        }
        let facts = facts::facts(&config.data_dir, &items, &registries, &content);
        facts.load().map_err(anyhow::Error::msg)?;
        let loot = self.0.loot.reload(&content).map_err(anyhow::Error::msg)?;
        let advancements = self.0.advancements.as_ref();
        let advancements = advancements
            .map(|a| a.prepare(config, &content))
            .transpose()
            .map_err(anyhow::Error::msg)?;
        let tagged = self.tagged().clone();
        let (tagged, providers) =
            tagged.again(config, &self.0.blocks, &self.0.biomes, &content.tags)?;
        let commit = self.commit(Commit {
            keep: keep.map(|world| (world, lists)),
            packs: Arc::clone(&packs),
            content: Arc::clone(&content),
            loot: Box::new(loot),
            advancements: advancements.map(|a| -> Box<dyn FnOnce() + Send> { Box::new(a) }),
            tagged,
        });
        Ok(Box::new(DataSet {
            tags: registries.tags,
            combat: Arc::new(CombatData::load_with(&version, &content.tags)?),
            command_tags: commands::command_tags(&content.tags),
            functions: Arc::new(functions::of(&packs, parts)),
            paths: self.paths(&version, &content),
            items,
            facts,
            providers,
            commit,
        }))
    }

    fn tagged(&self) -> std::sync::MutexGuard<'_, Tagged> {
        self.0.tagged.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn paths(&self, version: &Path, content: &Content) -> Option<Arc<PathStates>> {
        let report = std::fs::read_to_string(version.join("reports/path.json")).ok()?;
        let states = PathStates::from_report(&report, &self.0.blocks, &content.tags);
        states.ok().map(Arc::new)
    }

    fn commit(&self, commit: Commit) -> Box<dyn FnOnce() -> Result<(), String> + Send> {
        let live = Arc::clone(&self.0.packs);
        let files = Arc::clone(&self.0.files);
        let tagged = Arc::clone(&self.0.tagged);
        let editor = self.0.items.edits.clone();
        Box::new(move || {
            // First, because it is the only step that can fail.
            if let Some((world, lists)) = &commit.keep {
                let written = WorldFolder::new(world).write_data_packs(lists);
                written.map_err(|e| format!("level.dat is not written: {e}"))?;
            }
            *tagged.lock().unwrap_or_else(PoisonError::into_inner) = commit.tagged;
            live.replace(&commit.packs);
            files.forget();
            (commit.loot)();
            if let Some(advancements) = commit.advancements {
                advancements();
            }
            if let Some(editor) = editor {
                editor.reload(commit.content);
            }
            Ok(())
        })
    }
}

/// What the switch to the new data needs.
struct Commit {
    /// The world whose `level.dat` keeps the choice, when there was one.
    keep: Option<(PathBuf, Lists)>,
    packs: Arc<Packs>,
    content: Arc<Content>,
    loot: Box<dyn FnOnce() + Send>,
    advancements: Option<Box<dyn FnOnce() + Send>>,
    tagged: Tagged,
}

impl PackReload for Reload {
    fn packs(&self) -> Result<Vec<(String, bool)>, String> {
        let world = self.world()?;
        let lists = Self::lists(&world)?;
        let mut all = Packs::available(&world.join("datapacks"));
        let place = |id: &String| lists.enabled.iter().position(|e| e == id);
        all.sort_by_key(|id| (lists.disabled.contains(id), place(id).unwrap_or(usize::MAX)));
        Ok(all
            .into_iter()
            .map(|id| {
                let on = !lists.disabled.contains(&id);
                (id, on)
            })
            .collect())
    }

    fn read(&self, enabled: Option<&[String]>) -> Result<Box<DataSet>, String> {
        let world = self.world()?;
        let (lists, keep) = match enabled {
            Some(enabled) => (Self::chosen(&world, enabled)?, Some(world)),
            None => (Self::lists(&world)?, None),
        };
        self.data(lists, keep).map_err(|e| format!("{e:#}"))
    }
}
