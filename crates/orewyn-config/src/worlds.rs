//! The `[worlds]` table: the persistent worlds of an instance.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::RegionCompression;
use crate::config::settings::ConfigError;
use crate::config::world_table::{self, END, NETHER, OVERWORLD, WorldDef, WorldTable};

/// The ID of the one world that an instance has when the config names none.
pub const FALLBACK_WORLD: &str = "orewyn:world";

/// The `[worlds]` table as written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldsFile {
    /// The world that players join. Empty means the only world, or `orewyn:world`.
    pub default: String,
    /// The most worlds, persistent and temporary.
    pub max: u32,
    /// The folder of the saved worlds that plugins create.
    #[serde(rename = "saved-folder")]
    pub saved_folder: String,
    /// The most saved worlds; 0 refuses them.
    #[serde(rename = "max-saved")]
    pub max_saved: u32,
    /// Chunks around a player that the client sees and the instance loads.
    #[serde(rename = "view-distance")]
    pub view_distance: u32,
    /// Ticks between saves of changed chunks.
    #[serde(rename = "save-interval")]
    pub save_interval: u32,
    /// Ticks that a chunk with no player near it stays loaded.
    #[serde(rename = "unload-delay")]
    pub unload_delay: u32,
    /// Most neighbour updates of one chain; 0 for no limit.
    #[serde(rename = "max-chained-neighbor-updates")]
    pub max_chained_neighbor_updates: u32,
    /// Whether a full upgrade keeps the originals of the older files.
    #[serde(rename = "keep-upgrade-backup")]
    pub keep_upgrade_backup: bool,
    /// How chunks written to region files are compressed.
    #[serde(rename = "region-file-compression")]
    pub region_file_compression: RegionCompression,
    /// Folders outside a world that a link inside it may lead into.
    #[serde(rename = "allowed-links")]
    pub allowed_links: Vec<String>,
    /// One table for each persistent world.
    #[serde(flatten)]
    pub entries: BTreeMap<String, WorldTable>,
}

impl Default for WorldsFile {
    fn default() -> Self {
        Self {
            default: String::new(),
            max: 64,
            saved_folder: "worlds/saved".to_owned(),
            max_saved: 64,
            view_distance: 10,
            save_interval: 6000,
            unload_delay: 600,
            max_chained_neighbor_updates: 1_000_000,
            keep_upgrade_backup: true,
            region_file_compression: RegionCompression::Deflate,
            allowed_links: Vec::new(),
            entries: BTreeMap::new(),
        }
    }
}

/// The worlds, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldSettings {
    /// The world players join.
    pub default: String,
    /// The most worlds, persistent and temporary.
    pub max: usize,
    /// The folder of the saved worlds.
    pub saved_folder: String,
    /// The most saved worlds.
    pub max_saved: usize,
    /// The persistent worlds in world-ID order.
    pub worlds: Vec<WorldDef>,
    /// Whether the config names no world, so that [`FALLBACK_WORLD`] is the only one. Its
    /// generator gives way to what a stored world was made with.
    pub fallback: bool,
    /// Chunks around a player that the client sees and the instance loads.
    pub view_distance: u32,
    /// Ticks between saves.
    pub save_interval: u32,
    /// Ticks before an unwatched chunk unloads.
    pub unload_delay: u32,
    /// Most neighbour updates of one chain; 0 for no limit.
    pub max_chained_neighbor_updates: u32,
    /// Whether a full upgrade keeps the originals.
    pub keep_upgrade_backup: bool,
    /// How chunks written to region files are compressed.
    pub region_file_compression: RegionCompression,
    /// Folders outside a world that a link inside it may lead into.
    pub allowed_links: Vec<PathBuf>,
}

pub(crate) fn bad(reason: String) -> ConfigError {
    ConfigError::Value {
        key: "worlds",
        reason,
    }
}

/// Whether `id` is a world ID: `namespace:name`, with the plugin ID rules.
#[must_use]
pub fn valid_world_id(id: &str) -> bool {
    let seg = |s: &str, alpha: bool| {
        let mut c = s.chars();
        c.next()
            .is_some_and(|f| f.is_ascii_lowercase() || (!alpha && f.is_ascii_digit()))
            && c.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    };
    id.split_once(':').is_some_and(|(ns, name)| {
        seg(ns, true) && !name.is_empty() && name.split('/').all(|s| seg(s, false))
    })
}

/// Two worlds may share a save folder only when their dimension types differ, and only when
/// both or neither are read-only: the parts that they share would be written otherwise.
fn one_world_per_dimension(worlds: &[WorldDef]) -> Result<(), ConfigError> {
    let mut seen = BTreeMap::new();
    let mut access = BTreeMap::new();
    for w in worlds {
        let Some(storage) = &w.storage else { continue };
        let path: PathBuf = std::path::Path::new(&w.path).components().collect();
        let (first, read_only) = *access
            .entry((storage, path.clone()))
            .or_insert((&w.id, w.read_only));
        if read_only != w.read_only {
            return Err(bad(format!(
                "`{first}` and `{}` have the same `path`, so both or neither must be `read-only`",
                w.id
            )));
        }
        if let Some(other) = seen.insert((storage, path, &w.dimension), &w.id) {
            return Err(bad(format!(
                "`{other}` and `{}` have the same `path` and the same `type`",
                w.id
            )));
        }
    }
    Ok(())
}

/// `nether` and `end` stand on an overworld and name a world of that type, which no other
/// overworld names: a portal there leads back to one place.
fn links_are_dimensions(worlds: &[WorldDef]) -> Result<(), ConfigError> {
    let mut named = BTreeMap::new();
    for w in worlds {
        let links = [("nether", &w.nether, NETHER), ("end", &w.end, END)];
        for (key, target, dimension) in links {
            let Some(target) = target else { continue };
            let id = &w.id;
            if w.dimension != OVERWORLD {
                return Err(bad(format!(
                    "`{id}` has `{key}`, which only an overworld can have"
                )));
            }
            if !worlds
                .iter()
                .any(|t| t.id == *target && t.dimension == dimension)
            {
                return Err(bad(format!(
                    "`{id}` has `{key} = \"{target}\"`, which is not a configured world of type `{dimension}`"
                )));
            }
            if let Some(other) = named.insert(target, id) {
                return Err(bad(format!("`{other}` and `{id}` both name `{target}`")));
            }
        }
    }
    Ok(())
}

pub(crate) fn settings(f: WorldsFile) -> Result<WorldSettings, ConfigError> {
    if f.max == 0 {
        return Err(bad("`max` must be at least 1".to_owned()));
    }
    if f.max_saved > 0 && f.saved_folder.is_empty() {
        return Err(bad("`saved-folder` must name a folder".to_owned()));
    }
    let max = f.max as usize;
    let mut worlds = Vec::new();
    for (id, t) in f.entries {
        worlds.push(world_table::check(id, t)?);
    }
    let fallback = worlds.is_empty();
    if fallback {
        if !f.default.is_empty() && f.default != FALLBACK_WORLD {
            return Err(bad(format!(
                "`default` names `{}`, which is not configured",
                f.default
            )));
        }
        worlds.push(world_table::check(
            FALLBACK_WORLD.to_owned(),
            WorldTable::fallback(),
        )?);
    }
    if worlds.len() > max {
        return Err(bad(format!(
            "{} worlds are configured, but `max` is {max}",
            worlds.len()
        )));
    }
    one_world_per_dimension(&worlds)?;
    links_are_dimensions(&worlds)?;
    let default = match worlds.as_slice() {
        [only] if f.default.is_empty() => only.id.clone(),
        _ => f.default,
    };
    if !worlds.iter().any(|w| w.id == default) {
        return Err(bad(format!(
            "`default` must name a configured world, not `{default}`"
        )));
    }
    for (key, v, low, high) in [
        ("view-distance", f.view_distance, 2, 32),
        ("save-interval", f.save_interval, 1, u32::MAX),
        ("unload-delay", f.unload_delay, 0, u32::MAX),
    ] {
        if !(low..=high).contains(&v) {
            return Err(bad(format!("`{key}` must be {low} to {high}, not {v}")));
        }
    }
    Ok(WorldSettings {
        default,
        max,
        saved_folder: f.saved_folder,
        max_saved: f.max_saved as usize,
        worlds,
        fallback,
        view_distance: f.view_distance,
        save_interval: f.save_interval,
        unload_delay: f.unload_delay,
        max_chained_neighbor_updates: f.max_chained_neighbor_updates,
        keep_upgrade_backup: f.keep_upgrade_backup,
        region_file_compression: f.region_file_compression,
        allowed_links: f.allowed_links.into_iter().map(PathBuf::from).collect(),
    })
}
