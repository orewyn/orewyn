//! The test instances of the data packs in the default world's folder, and the structures
//! that an operator saves there, as vanilla lays both out.
//!
//! The files are read when an operator asks for a test, so a change needs no restart.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use orewyn_datapack::{Found, Packs, read_file};
use orewyn_shared::world::behaviour::StructureRotation;
use serde_json::Value;

use crate::config::Config;
use crate::model::{GameTests, Structure, TestDefinition, plain_id_part};
use crate::storage::anvil::{parse_structure, parse_structure_json, write_structure};

mod environment;
mod packs;

/// The longest JSON file of a test instance that is read.
const MAX_JSON: u64 = 64 * 1024;
/// The longest structure file that is read, compressed.
const MAX_STRUCTURE_FILE: u64 = 8 * 1024 * 1024;

#[derive(Debug)]
struct Folder {
    /// The folder of the saved default world, if it is saved.
    world: Option<PathBuf>,
    /// The data packs of that folder.
    packs: Arc<Packs>,
    /// The extracted vanilla data, whose structures every world has.
    vanilla: PathBuf,
    read_only: bool,
    data_version: i32,
    /// The structures that redstone saved, which have no file.
    kept: Mutex<BTreeMap<String, Structure>>,
}

/// The name of the file of `id` in a pack. `None` for an ID that could leave its folder.
fn entry(id: &str, kind: &str, extension: &str) -> Option<String> {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let plain = plain_id_part(namespace) && path.split('/').all(plain_id_part);
    plain.then(|| format!("data/{namespace}/{kind}/{path}.{extension}"))
}

/// The file of `id` under `root`, laid out as in a pack without its `data` folder.
fn file(root: &Path, id: &str, kind: &str, extension: &str) -> Option<PathBuf> {
    let entry = entry(id, kind, extension)?;
    Some(root.join(entry.strip_prefix("data/")?))
}

fn definition(id: &str, json: &Value) -> Option<TestDefinition> {
    let function = match json["type"].as_str()? {
        "minecraft:block_based" => None,
        "minecraft:function" => Some(json["function"].as_str()?.to_owned()),
        _ => return None,
    };
    let rotation = match json["rotation"].as_str() {
        None => StructureRotation::None,
        Some(name) => StructureRotation::ALL
            .into_iter()
            .find(|r| r.name() == name)?,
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
    /// The file of `id` in the last pack that has it.
    fn packed(&self, id: &str, kind: &str, extension: &str, max: u64) -> Option<Found> {
        self.packs.find(&entry(id, kind, extension)?, max)
    }

    /// The text of a pack's JSON file.
    fn json(&self, id: &str, kind: &str) -> Option<Result<String, std::io::Error>> {
        let found = self.packed(id, kind, "json", MAX_JSON)?;
        Some(found.and_then(|b| String::from_utf8(b).map_err(std::io::Error::other)))
    }

    /// The file of the structure `id`, and the path that names it in errors. A saved one wins
    /// over a pack's, as in vanilla.
    fn structure_file(&self, id: &str) -> Option<(PathBuf, Found)> {
        let saved = file(Path::new("generated"), id, "structure", "nbt")?;
        let found = self
            .world
            .as_ref()
            .and_then(|w| read_file(&w.join(&saved), MAX_STRUCTURE_FILE))
            .or_else(|| self.packed(id, "structure", "nbt", MAX_STRUCTURE_FILE))?;
        Some((saved, found))
    }

    fn resolve(&self, id: &str) -> Option<Structure> {
        let Some((path, found)) = self.structure_file(id) else {
            // Built in, unless a file has its name.
            if let Some(vanilla) = self.vanilla_structure(id) {
                return Some(vanilla);
            }
            return (id == "minecraft:empty").then(|| Structure {
                size: [1, 1, 1],
                blocks: Vec::new(),
                entities: Vec::new(),
            });
        };
        found
            .map_err(anyhow::Error::from)
            .and_then(|bytes| Ok(parse_structure(&bytes, &path)?))
            .inspect_err(|e| {
                tracing::warn!(
                minecraft.structure.id = %id,
                exception.message = %format_args!("{e:#}"),
                "a test structure was not read");
            })
            .ok()
    }
}

impl Folder {
    /// A template of the vanilla data, which `extract-data` keeps as JSON.
    fn vanilla_structure(&self, id: &str) -> Option<Structure> {
        // A filter names the file as the game has it.
        if self.packs.hides(&entry(id, "structure", "nbt")?) {
            return None;
        }
        let path = file(&self.vanilla.join("data"), id, "structure", "json")?;
        let text = std::fs::read_to_string(&path).ok()?;
        parse_structure_json(&text, &path)
            .inspect_err(|e| tracing::warn!("structure `{id}`: {e}"))
            .ok()
    }

    fn kept(&self) -> MutexGuard<'_, BTreeMap<String, Structure>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl GameTests for Folder {
    fn find(&self, id: &str) -> Option<TestDefinition> {
        let written = self.json(id, "test_instance")?;
        let written = written
            .inspect_err(|e| {
                tracing::warn!(
                minecraft.test.id = %id,
                exception.message = %e,
                "a test instance was not read");
            })
            .ok()?;
        let json: Value = serde_json::from_str(&written).unwrap_or_default();
        let Some(mut test) = definition(id, &json) else {
            tracing::warn!(minecraft.test.id = %id, "a test instance is not understood");
            return None;
        };
        let Some(conditions) = self.conditions(&json["environment"]) else {
            tracing::warn!(
                minecraft.test.id = %id,
                "the environment of a test instance is not understood"
            );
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
        let generated = self.world.as_ref().map(|w| w.join("generated"));
        let Some(path) = generated.and_then(|g| file(&g, id, "structure", "nbt")) else {
            return false;
        };
        // The file holds it from now on.
        self.forget(id);
        !self.read_only
            && write_structure(&path, structure, self.data_version)
                .inspect_err(|e| {
                    tracing::warn!(
                    minecraft.structure.id = %id,
                    exception.message = %e,
                    "a test structure was not read");
                })
                .is_ok()
    }
}

/// The test instances and structures of the data packs of `world` alone, for the fuzz
/// target.
#[cfg(feature = "bench")]
pub(super) fn of_world(world: PathBuf, packs: Arc<Packs>) -> impl GameTests {
    Folder {
        packs,
        vanilla: world.join("vanilla"),
        world: Some(world),
        read_only: true,
        data_version: 0,
        kept: Mutex::default(),
    }
}

/// The test instances of the default world, if a folder keeps it, and the structures: those
/// of its folder and those of the vanilla data.
pub(crate) fn of(
    config: &Config,
    packs: &Arc<Packs>,
) -> anyhow::Result<Option<Arc<dyn GameTests>>> {
    let world = crate::instance::player_store::saved_world(config);
    let vanilla = config.data_dir.join(crate::version::VERSION_NAME);
    // An instance with neither has nothing to read.
    if world.is_none() && !vanilla.join("version.json").is_file() {
        return Ok(None);
    }
    Ok(Some(Arc::new(Folder {
        packs: Arc::clone(packs),
        world: world.map(|w| PathBuf::from(&w.path)),
        read_only: world.is_none_or(|w| w.read_only),
        vanilla,
        data_version: crate::instance::first_party::data_version(&config.data_dir)?,
        kept: Mutex::default(),
    })))
}

#[cfg(test)]
#[path = "game_tests_tests.rs"]
mod tests;
