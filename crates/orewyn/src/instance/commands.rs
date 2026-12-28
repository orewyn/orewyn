//! The access lists and what the commands of the kernel need from the config.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::model::RegistrySync;
use orewyn_datapack::Packs;

use crate::config::{Cluster, Config, Mode, WorldDef};
use crate::instance::first_party::ANVIL;
use crate::kernel::{CommandEnv, CommandTags};
use crate::model::access::{Access, AccessFiles};
use crate::model::rules::{BorderSlot, RulesSlot, WeatherSlot};
use crate::model::tickets::SavedTickets;
use crate::model::time::ClockSlot;
use crate::model::values::SavedValues;
use crate::model::{GameMode, Setting};
use crate::plugin::{Part, Parts};
use crate::storage::anvil::{
    AnvilBorder, AnvilClock, AnvilRules, AnvilTickets, AnvilValues, AnvilWeather, END_CLOCK,
    OVERWORLD_CLOCK,
};
use anyhow::Context as _;

pub(crate) mod vanilla_data;
use vanilla_data::{block_entities, ordered_tags, tags};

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
    per_world(config, None, |world, _| {
        let (folder, clock) = of(world);
        let mut shares: Vec<&WorldDef> = saved()
            .filter(|w| of(w) == (folder.clone(), clock))
            .collect();
        shares.sort_by_key(|w| w.dimension != "minecraft:overworld");
        ClockSlot {
            id: format!("{}|{clock}", folder.display()),
            saved: Arc::new(AnvilClock {
                folder,
                clock,
                worlds: shares.iter().map(|w| w.id.clone()).collect(),
                read_only: world.read_only,
            }),
        }
    })
}

/// A value for each world with a storage, or with the storage `only`, from the world and the
/// folder that its `path` names.
fn per_world<T>(
    config: &Config,
    only: Option<&str>,
    value: impl Fn(&WorldDef, PathBuf) -> T,
) -> BTreeMap<String, T> {
    let worlds = config.worlds.worlds.iter().filter(|w| {
        let storage = w.storage.as_deref();
        storage.is_some_and(|s| only.is_none_or(|only| only == s))
    });
    worlds
        .map(|world| {
            let folder = Path::new(&world.path).components().collect();
            (world.id.clone(), value(world, folder))
        })
        .collect()
}

/// The game rules of each saved world: worlds of one save share them.
fn rules(config: &Config) -> BTreeMap<String, RulesSlot> {
    per_world(config, None, |world, folder| RulesSlot {
        id: folder.display().to_string(),
        saved: Arc::new(AnvilRules {
            folder,
            read_only: world.read_only,
        }),
    })
}

/// The weather of each saved world: worlds of one save share it.
fn weather(config: &Config) -> BTreeMap<String, WeatherSlot> {
    per_world(config, None, |world, folder| WeatherSlot {
        id: folder.display().to_string(),
        saved: Arc::new(AnvilWeather {
            folder,
            read_only: world.read_only,
        }),
    })
}

/// The world border of each saved world: worlds of one dimension of a save share it.
fn borders(config: &Config) -> BTreeMap<String, BorderSlot> {
    per_world(config, None, |world, folder| BorderSlot {
        id: format!("{}|{}", folder.display(), world.dimension),
        saved: Arc::new(AnvilBorder {
            folder,
            dimension: world.dimension.clone(),
            read_only: world.read_only,
        }),
    })
}

/// The chunk tickets of each saved world.
fn tickets(config: &Config) -> BTreeMap<String, Arc<dyn SavedTickets>> {
    // Only an Anvil save is a folder that can hold the file.
    per_world(
        config,
        Some(ANVIL),
        |world, folder| -> Arc<dyn SavedTickets> {
            Arc::new(AnvilTickets {
                folder,
                dimension: world.dimension.clone(),
                read_only: world.read_only,
            })
        },
    )
}

/// Where the plugin values of each saved world are kept.
fn world_values(config: &Config) -> BTreeMap<String, Arc<dyn SavedValues>> {
    // Only an Anvil save is a folder that can hold the file.
    per_world(
        config,
        Some(ANVIL),
        |world, folder| -> Arc<dyn SavedValues> {
            Arc::new(AnvilValues {
                folder,
                dimension: world.dimension.clone(),
                read_only: world.read_only,
            })
        },
    )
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

/// Replaces the config's `gamemode` with the one the default world keeps, and returns it.
///
/// # Errors
///
/// The file exists and cannot be read.
pub(crate) fn restore_default_game_mode(
    env: &CommandEnv,
    default_world: &str,
) -> anyhow::Result<Option<GameMode>> {
    let Some(slot) = env.rules.get(default_world) else {
        return Ok(None);
    };
    let saved = slot.saved.default_game_mode();
    let mode = saved.context("reading the saved default game mode")?;
    if let Some(mode) = mode {
        env.access.live().set(Setting::GameMode(mode));
    }
    Ok(mode)
}

/// The tags that commands read.
pub(crate) fn command_tags(all: &orewyn_datapack::Tags) -> CommandTags {
    CommandTags {
        dialog: ordered_tags(all, "dialog"),
        block: tags(all, "block"),
        entity: tags(all, "entity_type"),
        biome: tags(all, "worldgen/biome"),
        poi: tags(all, "point_of_interest_type"),
    }
}

/// The command settings of an instance.
pub(crate) fn env(
    config: &Config,
    access: Arc<Access>,
    packs: &Packs,
    tags_of: &orewyn_datapack::Tags,
) -> CommandEnv {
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
    let read = command_tags(tags_of);
    CommandEnv {
        functions: Arc::new(crate::instance::functions::of(packs, parts)),
        disabled,
        permissions: config.commands.permissions.clone(),
        access,
        clocks: clocks(config),
        rules: rules(config),
        borders: borders(config),
        weather: weather(config),
        tickets: tickets(config),
        world_values: world_values(config),
        pregeneration: Some(Arc::new(crate::instance::pregen_file::RunsFile(
            config.pregenerate_file.clone(),
        ))),
        dialog_tags: Arc::new(read.dialog),
        block_tags: Arc::new(read.block),
        entity_tags: Arc::new(read.entity),
        biome_tags: Arc::new(read.biome),
        poi_tags: Arc::new(read.poi),
        block_entities: Arc::new(block_entities(&config.data_dir)),
        seeds: BTreeMap::new(),
        broadcast_console: config.broadcast_to_ops.console,
        broadcast_rcon: config.broadcast_to_ops.rcon,
        offline_id: (config.mode == Mode::Offline).then_some(offline),
        // The rest is set where the instance has it.
        ..CommandEnv::default()
    }
}
