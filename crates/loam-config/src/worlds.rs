//! The `[worlds]` table: the persistent worlds of an instance.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::settings::ConfigError;

/// The ID of the one world that an instance has when the config names none.
pub const FALLBACK_WORLD: &str = "loam:world";

/// The `[worlds]` table as written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorldsFile {
    /// The world that players join. Empty means the only world, or `loam:world`.
    pub default: String,
    /// The most worlds, persistent and temporary.
    pub max: u32,
    /// One table for each persistent world.
    #[serde(flatten)]
    pub entries: BTreeMap<String, WorldTable>,
}

impl Default for WorldsFile {
    fn default() -> Self {
        Self {
            default: String::new(),
            max: 64,
            entries: BTreeMap::new(),
        }
    }
}

/// `[worlds."namespace:name"]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct WorldTable {
    /// Where a player appears: x, y, z.
    pub spawn: [f64; 3],
}

impl Default for WorldTable {
    fn default() -> Self {
        Self {
            spawn: [0.5, 64.0, 0.5],
        }
    }
}

/// One persistent world, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldDef {
    /// The world ID.
    pub id: String,
    /// The spawn point.
    pub spawn: (f64, f64, f64),
}

/// The worlds, checked.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldSettings {
    /// The world players join.
    pub default: String,
    /// The most worlds, persistent and temporary.
    pub max: usize,
    /// The persistent worlds in world-ID order.
    pub worlds: Vec<WorldDef>,
}

fn bad(reason: String) -> ConfigError {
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

pub(crate) fn settings(f: WorldsFile) -> Result<WorldSettings, ConfigError> {
    if f.max == 0 {
        return Err(bad("`max` must be at least 1".to_owned()));
    }
    let max = f.max as usize;
    let mut worlds = Vec::new();
    for (id, t) in f.entries {
        if !valid_world_id(&id) {
            return Err(bad(format!("`{id}` is not a world ID (`namespace:name`)")));
        }
        if id.starts_with("minecraft:") {
            return Err(bad(format!(
                "`{id}` uses the reserved namespace `minecraft`"
            )));
        }
        if t.spawn.iter().any(|v| !v.is_finite()) {
            return Err(bad(format!(
                "`{id}` has a spawn point that is not a number"
            )));
        }
        worlds.push(WorldDef {
            id,
            spawn: (t.spawn[0], t.spawn[1], t.spawn[2]),
        });
    }
    if worlds.is_empty() {
        if !f.default.is_empty() && f.default != FALLBACK_WORLD {
            return Err(bad(format!(
                "`default` names `{}`, which is not configured",
                f.default
            )));
        }
        let d = WorldTable::default();
        worlds.push(WorldDef {
            id: FALLBACK_WORLD.to_owned(),
            spawn: (d.spawn[0], d.spawn[1], d.spawn[2]),
        });
    }
    if worlds.len() > max {
        return Err(bad(format!(
            "{} worlds are configured, but `max` is {max}",
            worlds.len()
        )));
    }
    let default = if f.default.is_empty() && worlds.len() == 1 {
        worlds[0].id.clone()
    } else {
        f.default
    };
    if !worlds.iter().any(|w| w.id == default) {
        return Err(bad(format!(
            "`default` must name a configured world, not `{default}`"
        )));
    }
    Ok(WorldSettings {
        default,
        max,
        worlds,
    })
}
