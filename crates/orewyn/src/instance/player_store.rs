//! Player data in the save folder of the default world
//! ([ADR-0152](../../../docs/adr/ADR-0152-player-data-in-the-vanilla-format.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::Config;
use crate::kernel::PlayerSettings;
use crate::model::item::{ItemData, MapStore};
use crate::model::statistics::Statistics;
use crate::model::{CommandStore, GameMode, PlayerStore, SavedPlayer};
use crate::plugin::{Part, Parts};
use crate::storage::anvil::{
    AnvilCommandStorage, AnvilMaps, PlayerData, WorldFolder, player_nbt, player_of_nbt,
};
use crate::wire::encode_to_vec;
use orewyn_shared::world::physics::Physics;
use uuid::Uuid;

struct AnvilPlayers {
    folder: WorldFolder,
    data_version: i32,
    items: Arc<ItemData>,
}

const MODES: [GameMode; 4] = [
    GameMode::Survival,
    GameMode::Creative,
    GameMode::Adventure,
    GameMode::Spectator,
];

/// The player that a file's `data` holds; `None` for a game type that there is none of.
pub(super) fn saved_player(d: PlayerData, statistics: Statistics) -> Option<SavedPlayer> {
    let mode = *MODES.get(usize::try_from(d.game_type).ok()?)?;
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
        last_death: d.last_death.map(Box::new),
        effects: d.effects,
        absorption: d.absorption,
        food: d.food,
        exposure: d.exposure,
    })
}

/// What a file holds of a player.
pub(super) fn player_data(p: &SavedPlayer) -> PlayerData {
    let game_type = MODES.iter().position(|m| *m == p.mode).unwrap_or(0);
    PlayerData {
        dimension: p.dimension.clone(),
        position: p.position,
        rotation: p.rotation,
        game_type: i32::try_from(game_type).unwrap_or(0),
        flying: p.flying,
        items: p.items.clone(),
        health: p.health,
        experience: p.experience,
        recipes: p.recipes.clone(),
        waypoint: p.waypoint.clone(),
        respawn: p.respawn.as_deref().cloned(),
        tags: p.tags.clone(),
        last_death: p.last_death.as_deref().cloned(),
        effects: p.effects.clone(),
        absorption: p.absorption,
        food: p.food,
        exposure: p.exposure,
    }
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

    fn nbt(&self, uuid: Uuid, p: &SavedPlayer) -> Result<Vec<u8>, String> {
        let before = self.folder.read_player_bytes(uuid);
        let before = before.map_err(|e| e.to_string())?;
        let data = player_data(p);
        let nbt = player_nbt(before.as_deref(), uuid, &data, self.data_version);
        Ok(encode_to_vec(&nbt.map_err(|e| e.to_string())?))
    }

    fn set_nbt(&self, uuid: Uuid, nbt: &[u8]) -> Result<SavedPlayer, String> {
        let nbt = crate::model::compound(nbt)?;
        let (file, data) =
            player_of_nbt(&nbt, uuid, &self.items.table).map_err(|e| e.to_string())?;
        let kept = self.folder.write_player_bytes(uuid, &file);
        kept.map_err(|e| e.to_string())?;
        saved_player(data, self.folder.read_statistics(uuid))
            .ok_or_else(|| "no such game type".to_owned())
    }

    fn save(&self, uuid: Uuid, p: &SavedPlayer) -> Result<(), String> {
        let data = player_data(p);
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

/// The maps of the save.
fn maps(config: &Config) -> anyhow::Result<Option<Arc<dyn MapStore>>> {
    let version = crate::instance::first_party::data_version(&config.data_dir)?;
    let maps = match saved_world(config) {
        Some(world) => AnvilMaps::new(&world.path, version).read_only(world.read_only),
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
    Ok(Arc::new(AnvilCommandStorage::new(folder, version, read_only)))
}

/// The store of an instance: the folder of the default world. Without one, players are not
/// kept.
fn of(config: &Config, items: &Arc<ItemData>) -> anyhow::Result<Option<Arc<dyn PlayerStore>>> {
    let Some(world) = saved_world(config) else {
        return Ok(None);
    };
    let store: Arc<dyn PlayerStore> = Arc::new(AnvilPlayers {
        folder: WorldFolder::new(&world.path),
        data_version: crate::instance::first_party::data_version(&config.data_dir)?,
        items: Arc::clone(items),
    });
    // A read-only world gives its players back as it holds them and keeps nothing new.
    Ok(Some(if world.read_only {
        crate::instance::replay::detached::players(store)
    } else {
        store
    }))
}

/// The rules of players for the kernel: the game modes of the config, the
/// physics of the worlds and the store.
pub(crate) fn settings(
    config: &Config,
    physics: BTreeMap<String, Arc<dyn Physics>>,
    ids: &BTreeMap<String, i32>,
    shared: Option<&crate::instance::cluster::PlayerHolds>,
) -> anyhow::Result<PlayerSettings> {
    let crafting = Parts::of(&config.plugins.toggles)?.on(Part::Crafting);
    let items = crate::instance::item_data::load(&config.data_dir, ids, crafting)?;
    let version = config.data_dir.join(crate::version::VERSION_NAME);
    let combat = crate::kernel::combat::CombatData::load(&version)?;
    Ok(PlayerSettings {
        combat: Some(Arc::new(combat)),
        physics,
        store: match shared {
            Some(holds) => Some(holds.store(config, &items)?),
            None => of(config, &items)?,
        },
        maps: maps(config)?,
        command_storage: Some(command_storage(config)?),
        map_rules: Arc::new(crate::instance::vanilla::map_rules(&config.data_dir)?),
        tests: crate::instance::game_tests::of(config)?,
        items,
        ..crate::instance::settings::player_settings(config)
    })
}
