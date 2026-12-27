//! What stands in for a save and for the players of a replay: stores that read what is there
//! and write nothing, and the end that each player's commands go to.

use crate::config::Config;
use crate::kernel::replay::Header;
use crate::model::access::Access;
use crate::model::world_storage::{WorldMeta, WorldStorage};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use crate::model::item::{ItemKind, ItemStack, MapChange, MapStore, MapTarget};
use crate::model::map::MapData;
use crate::model::statistics::Statistics;
use crate::model::{Fed, PlayerStore, SavedPlayer, Setting};
use orewyn_shared::world::poi::Point;
use orewyn_shared::world::provider::{OldChunk, OldChunks};
use orewyn_shared::world::{Chunk, ChunkPos, DimensionType, Preset};
use uuid::Uuid;

/// A world storage that opens read-only and drops what it is told to save.
struct DetachedWorlds {
    inner: Arc<dyn WorldStorage>,
    /// The worlds that do not exist yet: every chunk of them is new.
    absent: Mutex<BTreeSet<String>>,
}

impl OldChunks for DetachedWorlds {
    fn may_hold_old_chunks(&self, world: &str) -> bool {
        let absent = self.absent.lock().unwrap_or_else(PoisonError::into_inner);
        let new = absent.contains(world);
        drop(absent);
        !new && self.inner.may_hold_old_chunks(world)
    }

    fn old_chunk(&self, world: &str, pos: ChunkPos) -> Result<Option<OldChunk>, String> {
        if self.may_hold_old_chunks(world) {
            self.inner.old_chunk(world, pos)
        } else {
            Ok(None)
        }
    }
}

impl WorldStorage for DetachedWorlds {
    fn open(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
    ) -> Result<WorldMeta, String> {
        if !Path::new(settings).exists() {
            let mut absent = self.absent.lock().unwrap_or_else(PoisonError::into_inner);
            absent.insert(world.to_owned());
            return Ok(WorldMeta::default());
        }
        self.inner.open_read_only(world, settings, dimension)
    }

    fn open_read_only(
        &self,
        world: &str,
        settings: &str,
        dimension: &DimensionType,
    ) -> Result<WorldMeta, String> {
        self.open(world, settings, dimension)
    }

    fn load(&self, world: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        let absent = self.absent.lock().unwrap_or_else(PoisonError::into_inner);
        if absent.contains(world) {
            return Ok(chunks.iter().map(|_| None).collect());
        }
        drop(absent);
        self.inner.load(world, chunks)
    }

    fn preset(&self, world: &str) -> Result<Option<Preset>, String> {
        let absent = self.absent.lock().unwrap_or_else(PoisonError::into_inner);
        if absent.contains(world) {
            return Ok(None);
        }
        drop(absent);
        self.inner.preset(world)
    }

    fn points_of_interest(
        &self,
        world: &str,
        chunks: &[ChunkPos],
    ) -> Option<Result<Vec<Point>, String>> {
        let absent = self.absent.lock().unwrap_or_else(PoisonError::into_inner);
        if absent.contains(world) {
            return Some(Ok(Vec::new()));
        }
        drop(absent);
        self.inner.points_of_interest(world, chunks)
    }

    fn save(&self, _world: &str, _chunks: &[Chunk]) -> Result<(), String> {
        Ok(())
    }

    fn saves_whole(&self) -> bool {
        self.inner.saves_whole()
    }

    fn rewrites_regions(&self) -> bool {
        self.inner.rewrites_regions()
    }

    fn close(&self, world: &str) -> Result<(), String> {
        self.inner.close(world)
    }
}

/// `inner`, writing nothing.
pub(crate) fn worlds(inner: Arc<dyn WorldStorage>) -> Arc<dyn WorldStorage> {
    Arc::new(DetachedWorlds {
        inner,
        absent: Mutex::default(),
    })
}

/// A player store that drops what it is told to keep.
struct DetachedPlayers(Arc<dyn PlayerStore>);

impl PlayerStore for DetachedPlayers {
    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String> {
        self.0.load(uuid)
    }

    fn statistics(&self, uuid: Uuid) -> Statistics {
        self.0.statistics(uuid)
    }

    fn save(&self, _uuid: Uuid, _player: &SavedPlayer) -> Result<(), String> {
        Ok(())
    }

    fn nbt(&self, uuid: Uuid, player: &SavedPlayer) -> Result<Vec<u8>, String> {
        self.0.nbt(uuid, player)
    }

    fn plugin_data(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        self.0.plugin_data(uuid)
    }

    fn set_plugin_data(&self, _uuid: Uuid, _data: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

/// `inner`, writing nothing.
pub(crate) fn players(inner: Arc<dyn PlayerStore>) -> Arc<dyn PlayerStore> {
    Arc::new(DetachedPlayers(inner))
}

/// Maps that read as the save does, and write nothing.
#[derive(Debug)]
struct DetachedMaps(Arc<dyn MapStore>);

impl MapStore for DetachedMaps {
    fn read(&self, id: i32) -> Result<Option<MapData>, String> {
        self.0.read(id)
    }

    fn write(&self, _id: i32, _map: &MapData) -> Result<(), String> {
        Ok(())
    }

    fn last_id(&self) -> Result<i32, String> {
        self.0.last_id()
    }

    fn writable(&self) -> bool {
        self.0.writable()
    }

    fn map_id(&self, stack: &ItemStack) -> Option<i32> {
        self.0.map_id(stack)
    }

    fn mark(&self, stack: &ItemStack) -> Option<MapChange> {
        self.0.mark(stack)
    }

    fn stamped(
        &self,
        kind: &Arc<ItemKind>,
        count: u8,
        base: &ItemStack,
        id: i32,
        mark: Option<MapChange>,
    ) -> Option<ItemStack> {
        self.0.stamped(kind, count, base, id, mark)
    }

    fn targets(&self, stack: &ItemStack) -> Vec<MapTarget> {
        self.0.targets(stack)
    }
}

pub(crate) fn maps(inner: Arc<dyn MapStore>) -> Arc<dyn MapStore> {
    Arc::new(DetachedMaps(inner))
}

/// The advancements and statistics of a replay.
pub(crate) fn progress(
    config: &Config,
    players: &mut crate::kernel::PlayerSettings,
    registries: &crate::model::RegistrySync,
) {
    let biomes = crate::instance::world_providers::biome_registry(registries);
    players.advancements = crate::instance::advancements::replayed(config, &players.items, biomes);
    players.statistic_keys = crate::instance::vanilla::statistic_keys(&config.data_dir);
}

/// Takes what the tick sent to the players, as their connections did.
pub(super) fn read_commands(kept: &mut [Fed]) {
    for fed in kept {
        if let Fed::Commands(queue) = fed {
            while queue.try_recv().is_ok() {}
        }
    }
}

/// The lists of the config, which write nothing, with the settings that the recording
/// started with.
///
/// # Errors
///
/// A list cannot be read.
pub(crate) fn access(config: &Config, header: &Header) -> anyhow::Result<Access> {
    let access = crate::instance::commands::access(config)?.detached();
    if let Some(mode) = header.default_game_mode {
        access.live().set(Setting::GameMode(mode));
    }
    Ok(access)
}
