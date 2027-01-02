//! Player data in the save folder of the default world
//! ([ADR-0152](../../../docs/adr/ADR-0152-player-data-in-the-vanilla-format.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::Config;
use crate::instance::portal_links::save;
use crate::kernel::PlayerSettings;
use crate::model::item::{ItemData, MapStore};
use crate::model::scoreboard::{Scoreboard, ScoreboardStore};
use crate::model::statistics::Statistics;
use crate::model::{CommandStore, PlayerStore, SavedPlayer};
use crate::storage::anvil::{
    AnvilCommandStorage, AnvilMaps, AnvilScoreboard, PlayerData, WorldFolder, player_file_nbt,
    player_nbt, player_of_nbt,
};
use orewyn_shared::world::physics::Physics;
use uuid::Uuid;

mod queued;

struct AnvilPlayers {
    folder: WorldFolder,
    data_version: i32,
    items: Arc<ItemData>,
}

/// The player that a file's `data` holds; `None` for a game type that there is none of.
pub(super) fn saved_player(d: PlayerData, statistics: Statistics) -> Option<SavedPlayer> {
    let mode = *PlayerData::MODES.get(usize::try_from(d.game_type).ok()?)?;
    Some(SavedPlayer {
        dimension: d.dimension,
        position: d.position,
        rotation: d.rotation,
        mode,
        flying: d.flying,
        items: d.items,
        health: d.health,
        experience: d.experience,
        recipes: d.recipes,
        statistics,
        waypoint: d.waypoint,
        respawn: d.respawn.map(Box::new),
        tags: d.tags,
        post_effects: d.post_effects,
        last_death: d.last_death.map(Box::new),
        effects: d.effects,
        absorption: d.absorption,
        food: d.food,
        exposure: d.exposure,
        shoulders: d.shoulders,
        attributes: d.attributes,
        root_vehicle: d.root_vehicle.map(Box::new),
    })
}

impl PlayerStore for AnvilPlayers {
    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String> {
        let data = self.folder.read_player(uuid, &self.items.table);
        let data = data.map_err(|e| e.to_string())?;
        Ok(data.and_then(|d| saved_player(d, self.folder.read_statistics(uuid))))
    }

    fn statistics(&self, uuid: Uuid) -> Statistics {
        self.folder.read_statistics(uuid)
    }

    fn plugin_data(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        let data = self.folder.read_player_values(uuid);
        data.map_err(|e| e.to_string())
    }

    fn set_plugin_data(&self, uuid: Uuid, data: &[u8]) -> Result<(), String> {
        let kept = self.folder.write_player_values(uuid, data);
        kept.map_err(|e| e.to_string())
    }

    fn stored_nbt(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, String> {
        let bytes = self.folder.read_player_bytes(uuid);
        let bytes = bytes.map_err(|e| e.to_string())?;
        let nbt = bytes.map(|b| player_file_nbt(&b, uuid).map_err(|e| e.to_string()));
        nbt.transpose()
    }

    fn nbt(&self, uuid: Uuid, p: &SavedPlayer) -> Result<Vec<u8>, String> {
        let before = self.folder.read_player_bytes(uuid);
        let before = before.map_err(|e| e.to_string())?;
        let data = PlayerData::of(p);
        let nbt = player_nbt(before.as_deref(), uuid, &data, self.data_version);
        nbt.map_err(|e| e.to_string())
    }

    fn read_nbt(&self, uuid: Uuid, nbt: &[u8]) -> Result<SavedPlayer, String> {
        let (_, data) = player_of_nbt(nbt, uuid, &self.items.table).map_err(|e| e.to_string())?;
        saved_player(data, self.folder.read_statistics(uuid))
            .ok_or_else(|| "no such game type".to_owned())
    }

    fn set_nbt(&self, uuid: Uuid, nbt: &[u8]) -> Result<SavedPlayer, String> {
        let player = self.read_nbt(uuid, nbt)?;
        let (file, _) = player_of_nbt(nbt, uuid, &self.items.table).map_err(|e| e.to_string())?;
        let kept = self.folder.write_player_bytes(uuid, &file);
        kept.map_err(|e| e.to_string())?;
        Ok(player)
    }

    fn save(&self, uuid: Uuid, p: &SavedPlayer) -> Result<(), String> {
        let data = PlayerData::of(p);
        self.folder
            .write_player(uuid, &data, self.data_version)
            .and_then(|()| {
                self.folder
                    .write_statistics(uuid, &p.statistics, self.data_version)
            })
            .map_err(|e| e.to_string())
    }
}

/// The default world, if `vanilla:anvil` or `linear:storage` keeps it in a folder, where
/// players and maps go.
pub(crate) fn saved_world(config: &Config) -> Option<&crate::config::WorldDef> {
    config
        .worlds
        .worlds
        .iter()
        .find(|w| w.id == config.worlds.default)
        .filter(|w| {
            let storage = w.storage.as_deref();
            storage
                .and_then(crate::instance::first_party::folder_format)
                .is_some()
        })
}

/// The folder of `world`, the default one, for its player files and maps: they name the
/// worlds that share the save by dimension, as vanilla does.
pub(crate) fn player_folder(config: &Config, world: &crate::config::WorldDef) -> WorldFolder {
    let own = save(world);
    let worlds = config.worlds.worlds.iter();
    let worlds = worlds.filter(|w| save(w) == own);
    WorldFolder::new(&world.path).with_worlds(worlds.map(|w| (w.dimension.clone(), w.id.clone())))
}

/// The maps of the save.
fn maps(config: &Config) -> anyhow::Result<Option<Arc<dyn MapStore>>> {
    let version = crate::instance::first_party::data_version(&config.data_dir)?;
    let maps = match saved_world(config) {
        Some(world) => {
            let folder = player_folder(config, world);
            AnvilMaps::of(folder, version).read_only(world.read_only)
        }
        None => AnvilMaps::unsaved(version),
    };
    Ok(Some(Arc::new(maps)))
}

/// The command storage of the save.
fn command_storage(config: &Config) -> anyhow::Result<Arc<dyn CommandStore>> {
    let version = crate::instance::first_party::data_version(&config.data_dir)?;
    let world = saved_world(config);
    let folder = world.map(|w| w.path.clone().into());
    let read_only = world.is_some_and(|w| w.read_only);
    Ok(Arc::new(AnvilCommandStorage::new(
        folder, version, read_only,
    )))
}

/// The scoreboard of the save: where it is kept, and what it holds now.
fn scoreboard(config: &Config) -> anyhow::Result<SavedScoreboard> {
    let Some(world) = saved_world(config) else {
        return Ok((None, Scoreboard::default()));
    };
    let store: Arc<dyn ScoreboardStore> = Arc::new(AnvilScoreboard {
        folder: world.path.clone().into(),
    });
    let saved = store.load().map_err(anyhow::Error::msg)?;
    let store = (!world.read_only).then_some(store);
    Ok((store, saved.unwrap_or_default()))
}

/// The store of an instance: the folder of the default world. Without one, players are not
/// kept.
fn of(config: &Config, items: &Arc<ItemData>) -> anyhow::Result<Option<Arc<dyn PlayerStore>>> {
    let Some(world) = saved_world(config) else {
        return Ok(None);
    };
    let store: Arc<dyn PlayerStore> = Arc::new(AnvilPlayers {
        folder: player_folder(config, world),
        data_version: crate::instance::first_party::data_version(&config.data_dir)?,
        items: Arc::clone(items),
    });
    // A read-only world gives its players back as it holds them and keeps nothing new.
    Ok(Some(if world.read_only {
        crate::instance::replay::detached::players(store)
    } else {
        Arc::new(queued::Queued::start(store)?)
    }))
}

type SavedScoreboard = (Option<Arc<dyn ScoreboardStore>>, Scoreboard);

/// The rules of players for the kernel: the game modes of the config, the
/// physics of the worlds and the store.
pub(crate) fn settings(
    config: &Config,
    physics: BTreeMap<String, Arc<dyn Physics>>,
    ids: &BTreeMap<String, i32>,
    shared: Option<&crate::instance::cluster::PlayerHolds>,
    packs: &Arc<orewyn_datapack::Packs>,
    content: &Arc<orewyn_datapack::Content>,
) -> anyhow::Result<PlayerSettings> {
    let items = crate::instance::item_data::load(&config.data_dir, ids, content)?;
    let version = config.data_dir.join(crate::version::VERSION_NAME);
    let combat = crate::kernel::combat::CombatData::load_with(&version, content)?;
    let (scoreboard, saved_scoreboard) = scoreboard(config)?;
    Ok(PlayerSettings {
        scoreboard,
        saved_scoreboard,
        combat: Some(Arc::new(combat)),
        physics,
        store: match shared {
            Some(holds) => Some(holds.store(config, &items)?),
            None => of(config, &items)?,
        },
        maps: maps(config)?,
        command_storage: Some(command_storage(config)?),
        map_rules: Arc::new(crate::instance::vanilla::map_rules(&config.data_dir)?),
        tests: crate::instance::game_tests::of(config, packs)?,
        statistic_keys: crate::instance::vanilla::statistic_keys(&config.data_dir),
        items,
        ..crate::instance::settings::player_settings(config)
    })
}
