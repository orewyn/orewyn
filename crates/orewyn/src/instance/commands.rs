//! The access lists and what the commands of the kernel need from the config.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::model::RegistrySync;

use crate::config::{Cluster, Config, Mode, WorldDef};
use crate::kernel::CommandEnv;
use crate::model::Spawns;
use crate::model::access::{Access, AccessFiles};
use crate::model::rules::{BorderSlot, RulesSlot, WeatherSlot};
use crate::model::tickets::SavedTickets;
use crate::model::time::ClockSlot;
use crate::model::values::SavedValues;
use crate::plugin::{Part, Parts};
use crate::storage::anvil::{
    AnvilBorder, AnvilClock, AnvilRules, AnvilTickets, AnvilValues, AnvilWeather, END_CLOCK,
    OVERWORLD_CLOCK,
};
use crate::vanilla::worldgen::features::Tags;
use anyhow::Context as _;

/// Reads the access lists of the config.
///
/// # Errors
///
/// A list cannot be read or is not in the vanilla format.
pub(crate) fn access(config: &Config) -> anyhow::Result<Access> {
    let files = AccessFiles {
        ops: config.ops_file.clone(),
        whitelist: config.whitelist_file.clone(),
        banned_players: config.banned_players_file.clone(),
        banned_ips: config.banned_ips_file.clone(),
    };
    Access::load(files, Arc::new(crate::instance::settings::live(config)))
        .context("reading the access lists")
}

/// The members of each tag of a registry, such as `block`; empty without the vanilla data.
fn tags(config: &Config, registry: &str) -> BTreeMap<String, BTreeSet<String>> {
    let dir = config.data_dir.join(crate::version::VERSION_NAME);
    Tags::load(&dir, registry)
        .all()
        .map(|(tag, members)| (format!("minecraft:{tag}"), members.clone()))
        .collect()
}

/// The block entity type of each block that has one, empty without the vanilla data.
fn block_entities(config: &Config) -> BTreeMap<String, String> {
    let dir = config.data_dir.join(crate::version::VERSION_NAME);
    let report = std::fs::read_to_string(dir.join("reports/block_entities.json"));
    let report = report
        .ok()
        .and_then(|text| serde_json::from_str::<BTreeMap<String, serde_json::Value>>(&text).ok());
    let kind = |(block, entry): (String, serde_json::Value)| {
        let id = entry.get("compound")?.get("id")?.get("string")?;
        Some((block, id.as_str()?.to_owned()))
    };
    report.into_iter().flatten().filter_map(kind).collect()
}

/// The clock of each saved world: worlds of one save share the overworld's, and the End has
/// its own.
fn clocks(config: &Config) -> BTreeMap<String, ClockSlot> {
    let of = |w: &WorldDef| {
        let folder: PathBuf = Path::new(&w.path).components().collect();
        let clock = if w.dimension == "minecraft:the_end" {
            END_CLOCK
        } else {
            OVERWORLD_CLOCK
        };
        (folder, clock)
    };
    let saved = || config.worlds.worlds.iter().filter(|w| w.storage.is_some());
    saved()
        .map(|world| {
            let (folder, clock) = of(world);
            let mut shares: Vec<&WorldDef> = saved()
                .filter(|w| of(w) == (folder.clone(), clock))
                .collect();
            shares.sort_by_key(|w| w.dimension != "minecraft:overworld");
            let slot = ClockSlot {
                id: format!("{}|{clock}", folder.display()),
                saved: Arc::new(AnvilClock {
                    folder,
                    clock,
                    worlds: shares.iter().map(|w| w.id.clone()).collect(),
                    read_only: world.read_only,
                }),
            };
            (world.id.clone(), slot)
        })
        .collect()
}

/// The game rules of each saved world: worlds of one save share them.
fn rules(config: &Config) -> BTreeMap<String, RulesSlot> {
    let saved = config.worlds.worlds.iter().filter(|w| w.storage.is_some());
    saved
        .map(|world| {
            let folder: PathBuf = Path::new(&world.path).components().collect();
            let slot = RulesSlot {
                id: folder.display().to_string(),
                saved: Arc::new(AnvilRules {
                    folder,
                    read_only: world.read_only,
                }),
            };
            (world.id.clone(), slot)
        })
        .collect()
}

/// The weather of each saved world: worlds of one save share it.
fn weather(config: &Config) -> BTreeMap<String, WeatherSlot> {
    let saved = config.worlds.worlds.iter().filter(|w| w.storage.is_some());
    saved
        .map(|world| {
            let folder: PathBuf = Path::new(&world.path).components().collect();
            let slot = WeatherSlot {
                id: folder.display().to_string(),
                saved: Arc::new(AnvilWeather {
                    folder,
                    read_only: world.read_only,
                }),
            };
            (world.id.clone(), slot)
        })
        .collect()
}

/// The world border of each saved world: worlds of one dimension of a save share it.
fn borders(config: &Config) -> BTreeMap<String, BorderSlot> {
    let saved = config.worlds.worlds.iter().filter(|w| w.storage.is_some());
    saved
        .map(|world| {
            let folder: PathBuf = Path::new(&world.path).components().collect();
            let slot = BorderSlot {
                id: format!("{}|{}", folder.display(), world.dimension),
                saved: Arc::new(AnvilBorder {
                    folder,
                    dimension: world.dimension.clone(),
                    read_only: world.read_only,
                }),
            };
            (world.id.clone(), slot)
        })
        .collect()
}

/// The chunk tickets of each saved world.
fn tickets(config: &Config) -> BTreeMap<String, Arc<dyn SavedTickets>> {
    // Only an Anvil save is a folder that can hold the file.
    let saved = config
        .worlds
        .worlds
        .iter()
        .filter(|w| w.storage.as_deref() == Some("vanilla:anvil"));
    saved
        .map(|world| {
            let saved: Arc<dyn SavedTickets> = Arc::new(AnvilTickets {
                folder: Path::new(&world.path).components().collect(),
                dimension: world.dimension.clone(),
                read_only: world.read_only,
            });
            (world.id.clone(), saved)
        })
        .collect()
}

/// Where the plugin values of each saved world are kept.
fn world_values(config: &Config) -> BTreeMap<String, Arc<dyn SavedValues>> {
    // Only an Anvil save is a folder that can hold the file.
    let saved = config
        .worlds
        .worlds
        .iter()
        .filter(|w| w.storage.as_deref() == Some("vanilla:anvil"));
    saved
        .map(|world| {
            let saved: Arc<dyn SavedValues> = Arc::new(AnvilValues {
                folder: Path::new(&world.path).components().collect(),
                dimension: world.dimension.clone(),
                read_only: world.read_only,
            });
            (world.id.clone(), saved)
        })
        .collect()
}

/// The names of the dialog registry in the order the client numbers them, for `/dialog`.
pub(crate) fn dialogs(sync: &RegistrySync) -> Arc<[String]> {
    let found = sync
        .registries
        .iter()
        .find(|(n, _)| n == "minecraft:dialog");
    found
        .map(|(_, entries)| entries.as_slice().into())
        .unwrap_or_default()
}

/// The command settings of an instance.
pub(crate) fn env(config: &Config, access: Arc<Access>) -> CommandEnv {
    let offline: fn(&str) -> uuid::Uuid = crate::net::auth::offline_uuid;
    let mut disabled: BTreeSet<String> = config.commands.disabled.iter().cloned().collect();
    // Only the players of a proxy can be moved, and those are on a game instance. The proxy
    // holds their connections, and so the idle timeout.
    let missing = if matches!(config.cluster, Cluster::Game { .. }) {
        "setidletimeout"
    } else {
        "instance"
    };
    disabled.insert(missing.to_owned());
    let parts = Parts::of(&config.plugins.toggles).unwrap_or_default();
    if !parts.on(Part::Commands) {
        disabled.extend(crate::kernel::game_commands());
    }
    CommandEnv {
        replaying: false,
        functions: Arc::new(crate::instance::functions::of(config, parts)),
        disabled,
        permissions: config.commands.permissions.clone(),
        access,
        cluster: None,
        spawns: Spawns::default(),
        clocks: clocks(config),
        rules: rules(config),
        borders: borders(config),
        weather: weather(config),
        tickets: tickets(config),
        world_values: world_values(config),
        pregeneration: Some(Arc::new(crate::instance::pregen_file::RunsFile(
            config.pregenerate_file.clone(),
        ))),
        // Set once the database is there.
        backups: None,
        block_tags: Arc::new(tags(config, "block")),
        entity_tags: Arc::new(tags(config, "entity_type")),
        biomes: Arc::default(),
        biome_tags: Arc::new(tags(config, "worldgen/biome")),
        block_entities: Arc::new(block_entities(config)),
        dialogs: Arc::default(),
        seeds: BTreeMap::new(),
        broadcast_console: config.broadcast_to_ops.console,
        broadcast_rcon: config.broadcast_to_ops.rcon,
        offline_id: (config.mode == Mode::Offline).then_some(offline),
        directory: None,
    }
}
