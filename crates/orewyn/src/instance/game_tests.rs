//! The test instances of the data packs in the default world's folder, and the structures
//! that an operator saves there, as vanilla lays both out.
//!
//! The files are read when an operator asks for a test, so a change needs no restart.
//! `ponytail:` every pack counts, whatever the world's enabled list says. Upgrade path:
//! data packs as a whole.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde_json::Value;

use crate::config::Config;
use crate::model::{GameTests, Structure, TestDefinition, TestRotation};
use crate::storage::anvil::{parse_structure, write_structure};
use crate::vanilla::worldgen::features::StateRegistry;
use environment::MAX_NESTING;
use pack::Pack;

mod environment;
mod pack;
mod turn;

/// The longest JSON file of a test instance that is read.
const MAX_JSON: u64 = 64 * 1024;
/// The longest structure file that is read, compressed.
const MAX_STRUCTURE_FILE: u64 = 8 * 1024 * 1024;

struct Folder {
    world: PathBuf,
    read_only: bool,
    data_version: i32,
    /// `data/vanilla/<version>`, for the states of a turned structure.
    vanilla: PathBuf,
    /// Read when the first structure is turned.
    states: OnceLock<Option<StateRegistry>>,
}

/// The file of `id` under `root`, in the folder `kind` of its namespace. `None` for an ID
/// that could leave that folder.
fn file(root: &Path, id: &str, kind: &str, extension: &str) -> Option<PathBuf> {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
            })
    };
    if !plain(namespace) || !path.split('/').all(plain) {
        return None;
    }
    Some(
        root.join(namespace)
            .join(kind)
            .join(format!("{path}.{extension}")),
    )
}

fn definition(id: &str, json: &Value) -> Option<TestDefinition> {
    let function = match json["type"].as_str()? {
        "minecraft:block_based" => None,
        "minecraft:function" => Some(json["function"].as_str()?.to_owned()),
        _ => return None,
    };
    let rotation = match json["rotation"].as_str() {
        None | Some("none") => TestRotation::None,
        Some("clockwise_90") => TestRotation::Clockwise90,
        Some("180") => TestRotation::Half,
        Some("counterclockwise_90") => TestRotation::Counterclockwise90,
        Some(_) => return None,
    };
    let ticks = |key: &str| json[key].as_i64().and_then(|n| i32::try_from(n).ok());
    Some(TestDefinition {
        id: id.to_owned(),
        function,
        // An environment may be written out in place; vanilla names it then by its type.
        environment: json["environment"]
            .as_str()
            .or_else(|| json["environment"]["type"].as_str())
            .unwrap_or("minecraft:default")
            .to_owned(),
        conditions: Vec::new(),
        structure_id: json["structure"].as_str()?.to_owned(),
        structure: None,
        rotation,
        setup_ticks: ticks("setup_ticks").unwrap_or(0).max(0),
        max_ticks: ticks("max_ticks").filter(|t| *t > 0)?,
        required: json["required"].as_bool().unwrap_or(true),
        sky_access: json["sky_access"].as_bool().unwrap_or(false),
    })
}

impl Folder {
    /// The packs, in the order of their names.
    fn packs(&self) -> Vec<Pack> {
        let entries = std::fs::read_dir(self.world.join("datapacks"));
        let mut paths: Vec<PathBuf> = entries
            .into_iter()
            .flatten()
            .filter_map(|e| Some(e.ok()?.path()))
            .collect();
        paths.sort();
        paths.into_iter().filter_map(Pack::at).collect()
    }

    /// The file of `id` in the last pack that has it.
    fn packed(&self, id: &str, kind: &str, extension: &str, max: u64) -> Option<pack::Found> {
        let entry = file(Path::new("data"), id, kind, extension)?;
        self.packs().iter().rev().find_map(|p| p.read(&entry, max))
    }

    /// The text of a pack's JSON file.
    fn json(&self, id: &str, kind: &str) -> Option<Result<String, std::io::Error>> {
        let found = self.packed(id, kind, "json", MAX_JSON)?;
        Some(found.and_then(|b| String::from_utf8(b).map_err(std::io::Error::other)))
    }

    /// A saved structure wins over a pack's, as in vanilla.
    fn structure(&self, id: &str) -> Option<Structure> {
        if id == "minecraft:empty" {
            return Some(Structure {
                size: [1, 1, 1],
                blocks: Vec::new(),
            });
        }
        let saved = file(Path::new("generated"), id, "structure", "nbt")?;
        let found = Pack::Folder(self.world.clone())
            .read(&saved, MAX_STRUCTURE_FILE)
            .or_else(|| self.packed(id, "structure", "nbt", MAX_STRUCTURE_FILE))?;
        found
            .map_err(anyhow::Error::from)
            .and_then(|bytes| Ok(parse_structure(&bytes, &saved)?))
            .inspect_err(|e| tracing::warn!("structure `{id}`: {e:#}"))
            .ok()
    }
}

impl GameTests for Folder {
    fn find(&self, id: &str) -> Option<TestDefinition> {
        let written = self.json(id, "test_instance")?;
        let written = written
            .inspect_err(|e| tracing::warn!("test instance `{id}`: {e}"))
            .ok()?;
        let json: Value = serde_json::from_str(&written).unwrap_or_default();
        let Some(mut test) = definition(id, &json) else {
            tracing::warn!("test instance `{id}` is not understood");
            return None;
        };
        let Some(conditions) = self.conditions(&json["environment"], MAX_NESTING) else {
            tracing::warn!("test instance `{id}`: its environment is not understood");
            return None;
        };
        test.conditions = conditions;
        test.structure = self.structure(&test.structure_id);
        Some(test)
    }

    fn save(&self, id: &str, structure: &Structure) -> bool {
        let Some(path) = file(&self.world.join("generated"), id, "structure", "nbt") else {
            return false;
        };
        !self.read_only
            && write_structure(&path, structure, self.data_version)
                .inspect_err(|e| tracing::warn!("structure `{id}`: {e}"))
                .is_ok()
    }

    fn turn(&self, structure: &Structure, by: TestRotation) -> Structure {
        if by == TestRotation::None {
            return structure.clone();
        }
        // `ponytail:` the first turn reads the block report on the tick.
        let states = self.states.get_or_init(|| {
            StateRegistry::load(&self.vanilla)
                .inspect_err(|e| tracing::warn!("the blocks of a structure are not turned: {e}"))
                .ok()
        });
        turn::turned(structure, by, states.as_ref())
    }
}

/// The test instances of the default world, if a folder keeps it.
pub(crate) fn of(config: &Config) -> anyhow::Result<Option<Arc<dyn GameTests>>> {
    let Some(world) = crate::instance::player_store::saved_world(config) else {
        return Ok(None);
    };
    Ok(Some(Arc::new(Folder {
        world: PathBuf::from(&world.path),
        read_only: world.read_only,
        data_version: crate::instance::first_party::data_version(&config.data_dir)?,
        vanilla: config.data_dir.join(crate::version::VERSION_NAME),
        states: OnceLock::new(),
    })))
}

#[cfg(test)]
#[path = "game_tests_tests.rs"]
mod tests;
