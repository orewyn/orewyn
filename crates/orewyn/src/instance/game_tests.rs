//! The test instances of the data packs in the default world's folder, and the structures
//! that an operator saves there, as vanilla lays both out.
//!
//! The files are read when an operator asks for a test, so a change needs no restart.
//! `ponytail:` only packs that are folders, and every one of them counts, whatever the
//! world's enabled list says. Upgrade path: data packs as a whole.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use crate::config::Config;
use crate::model::{GameTests, Structure, TestDefinition, plain_id_part};
use crate::storage::anvil::{read_structure, write_structure};
use environment::MAX_NESTING;

mod environment;

/// The longest JSON file of a test instance that is read.
const MAX_JSON: u64 = 64 * 1024;

struct Folder {
    world: PathBuf,
    read_only: bool,
    data_version: i32,
    /// The structures that redstone saved, which have no file.
    kept: Mutex<BTreeMap<String, Structure>>,
}

/// The file of `id` under `root`, in the folder `kind` of its namespace. `None` for an ID
/// that could leave that folder.
fn file(root: &Path, id: &str, kind: &str, extension: &str) -> Option<PathBuf> {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    if !plain_id_part(namespace) || !path.split('/').all(plain_id_part) {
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
        setup_ticks: ticks("setup_ticks").unwrap_or(0).max(0),
        max_ticks: ticks("max_ticks").filter(|t| *t > 0)?,
        required: json["required"].as_bool().unwrap_or(true),
        sky_access: json["sky_access"].as_bool().unwrap_or(false),
    })
}

impl Folder {
    /// The `data` folders of the packs, in the order of their names.
    fn packs(&self) -> Vec<PathBuf> {
        let entries = std::fs::read_dir(self.world.join("datapacks"));
        let mut packs: Vec<PathBuf> = entries
            .into_iter()
            .flatten()
            .filter_map(|e| Some(e.ok()?.path().join("data")))
            .collect();
        packs.sort();
        packs
    }

    /// A saved structure wins over a pack's, as in vanilla.
    fn resolve(&self, id: &str) -> Option<Structure> {
        let mut roots = self.packs();
        roots.push(self.world.join("generated"));
        let found = roots
            .iter()
            .rev()
            .find_map(|root| file(root, id, "structure", "nbt").filter(|path| path.is_file()));
        let Some(found) = found else {
            // Built in, unless a file has its name.
            return (id == "minecraft:empty").then(|| Structure {
                size: [1, 1, 1],
                blocks: Vec::new(),
                entities: Vec::new(),
            });
        };
        read_structure(&found)
            .inspect_err(|e| tracing::warn!("structure `{id}`: {e}"))
            .ok()
    }
}

/// The text of the file, if it is no longer than [`MAX_JSON`].
fn text(path: &Path) -> Option<String> {
    let small = std::fs::metadata(path).ok()?.len() <= MAX_JSON;
    small.then(|| std::fs::read_to_string(path).ok()).flatten()
}

impl Folder {
    fn kept(&self) -> MutexGuard<'_, BTreeMap<String, Structure>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl GameTests for Folder {
    fn find(&self, id: &str) -> Option<TestDefinition> {
        // A later pack wins.
        let path = self.packs().iter().rev().find_map(|data| {
            file(data, id, "test_instance", "json").filter(|path| path.is_file())
        })?;
        let json: Value = serde_json::from_str(&text(&path)?).unwrap_or_default();
        let Some(mut test) = definition(id, &json) else {
            tracing::warn!("test instance `{id}` is not understood: {}", path.display());
            return None;
        };
        let Some(conditions) = self.conditions(&json["environment"], MAX_NESTING) else {
            tracing::warn!("test instance `{id}`: its environment is not understood");
            return None;
        };
        test.conditions = conditions;
        test.structure = self.resolve(&test.structure_id);
        Some(test)
    }

    fn structure(&self, id: &str) -> Option<Structure> {
        let kept = self.kept().get(id).cloned();
        kept.or_else(|| self.resolve(id))
    }

    fn keep(&self, id: &str, structure: Structure) {
        self.kept().insert(id.to_owned(), structure);
    }

    fn forget(&self, id: &str) {
        self.kept().remove(id);
    }

    fn save(&self, id: &str, structure: &Structure) -> bool {
        let Some(path) = file(&self.world.join("generated"), id, "structure", "nbt") else {
            return false;
        };
        // The file holds it from now on.
        self.forget(id);
        !self.read_only
            && write_structure(&path, structure, self.data_version)
                .inspect_err(|e| tracing::warn!("structure `{id}`: {e}"))
                .is_ok()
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
        kept: Mutex::default(),
    })))
}

#[cfg(test)]
#[path = "game_tests_tests.rs"]
mod tests;
