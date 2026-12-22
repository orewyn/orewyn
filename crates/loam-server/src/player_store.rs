//! Player data in the save folder of the default world
//! ([ADR 0201](../../../docs/adr/0201-player-data-in-the-vanilla-format.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_config::Config;
use loam_kernel::PlayerSettings;
use loam_model::{GameMode, PlayerStore, SavedPlayer};
use loam_storage::anvil::{PlayerData, WorldFolder};
use loam_world::physics::Physics;
use uuid::Uuid;

struct AnvilPlayers {
    folder: WorldFolder,
    data_version: i32,
}

const MODES: [GameMode; 4] = [
    GameMode::Survival,
    GameMode::Creative,
    GameMode::Adventure,
    GameMode::Spectator,
];

impl PlayerStore for AnvilPlayers {
    fn load(&self, uuid: Uuid) -> Result<Option<SavedPlayer>, String> {
        let data = self.folder.read_player(uuid).map_err(|e| e.to_string())?;
        Ok(data.and_then(|d| {
            let mode = *MODES.get(usize::try_from(d.game_type).ok()?)?;
            Some(SavedPlayer {
                dimension: d.dimension,
                position: d.position,
                rotation: d.rotation,
                mode,
                flying: d.flying,
            })
        }))
    }

    fn save(&self, uuid: Uuid, p: &SavedPlayer) -> Result<(), String> {
        let game_type = MODES.iter().position(|m| *m == p.mode).unwrap_or(0);
        let data = PlayerData {
            dimension: p.dimension.clone(),
            position: p.position,
            rotation: p.rotation,
            game_type: i32::try_from(game_type).unwrap_or(0),
            flying: p.flying,
        };
        self.folder
            .write_player(uuid, &data, self.data_version)
            .map_err(|e| e.to_string())
    }
}

/// The store of an instance: the folder of the default world, if
/// `vanilla:anvil` keeps it. Without one, players are not kept.
fn of(config: &Config) -> anyhow::Result<Option<Arc<dyn PlayerStore>>> {
    let folder = config
        .worlds
        .worlds
        .iter()
        .find(|w| w.id == config.worlds.default)
        .filter(|w| w.storage.as_deref() == Some("vanilla:anvil"));
    let Some(world) = folder else {
        return Ok(None);
    };
    Ok(Some(Arc::new(AnvilPlayers {
        folder: WorldFolder::new(&world.path),
        data_version: crate::first_party::data_version(&config.data_dir)?,
    })))
}

/// The rules of players for the kernel: the game modes of the config, the
/// physics of the worlds and the store.
pub(crate) fn settings(
    config: &Config,
    physics: BTreeMap<String, Arc<dyn Physics>>,
) -> anyhow::Result<PlayerSettings> {
    Ok(PlayerSettings {
        physics,
        store: of(config)?,
        ..crate::settings::player_settings(config)
    })
}
