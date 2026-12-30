//! The registry entries that the data packs add, which clients get after vanilla's
//! ([ADR-2615](../../../../../docs/adr/ADR-2615-plugins-add-registry-entries-as-data.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_datapack::{Content, Packs};
use orewyn_registry::{Candidate, Known, REGISTRIES, Refused};
use orewyn_shared::world::BlockRegistry;

use crate::model::RegistrySync;

/// The longest file of an entry that is read.
const MAX_FILE: u64 = 1 << 20;

/// The registry folder and the ID that `path` of a pack gives, if `folders` has the folder.
fn entry_of<'a>(path: &str, folders: &'a BTreeSet<String>) -> Option<(&'a str, String)> {
    let rest = path.strip_prefix("data/")?.strip_suffix(".json")?;
    let (namespace, rest) = rest.split_once('/')?;
    folders.iter().find_map(|folder| {
        let name = rest.strip_prefix(folder.as_str())?.strip_prefix('/')?;
        Some((folder.as_str(), format!("{namespace}:{name}")))
    })
}

pub(super) fn left_out(registry: &str, id: &str, why: &str) {
    tracing::warn!(
        file.path = %format_args!("{registry}/{id}"),
        exception.message = %why,
        "an entry of a data pack is left out"
    );
}

/// The entries that the packs ask to add. An entry of another registry that clients are sent
/// is named in the log.
pub(super) fn read(packs: &Packs, sync: &RegistrySync) -> Vec<Candidate> {
    // The dialogs of packs have a reader of their own.
    let folders: BTreeSet<String> = sync
        .registries
        .iter()
        .map(|(name, _)| name.strip_prefix("minecraft:").unwrap_or(name).to_owned())
        .filter(|name| name != "dialog")
        .chain(REGISTRIES.map(str::to_owned))
        .collect();
    let mut found = BTreeMap::new();
    packs.each(
        |path| entry_of(path, &folders).is_some(),
        MAX_FILE,
        |path, bytes| {
            let Some((registry, id)) = entry_of(path, &folders) else {
                return;
            };
            let json = bytes
                .map_err(|e| e.to_string())
                .and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()));
            found.insert((registry.to_owned(), id), json);
        },
    );
    let mut out = Vec::new();
    for ((registry, id), json) in found {
        if REGISTRIES.contains(&registry.as_str()) {
            out.push(Candidate { registry, id, json });
        } else {
            left_out(&registry, &id, "data packs cannot add to this registry");
        }
    }
    out
}

type Numbers = BTreeMap<String, BTreeMap<String, i32>>;

/// The file of each entry of `registry` that is asked for, the last of an ID over the
/// others. A file that would replace one of vanilla's is refused, and must not be read.
pub(super) fn files_of(
    candidates: &[Candidate],
    registry: &str,
    vanilla: &Numbers,
) -> BTreeMap<String, serde_json::Value> {
    let asked = candidates.iter().filter(|c| c.registry == registry);
    let files = asked.filter_map(|c| Some((orewyn_registry::full(&c.id), c.json.clone().ok()?)));
    let taken = vanilla.get(registry);
    files
        .filter(|(id, _)| taken.is_none_or(|ids| !ids.contains_key(id.as_str())))
        .collect()
}

/// Keeps those that got a number.
pub(super) fn keep_numbered(
    files: &mut BTreeMap<String, serde_json::Value>,
    registry: &str,
    numbers: &Numbers,
) {
    let numbered = numbers.get(registry);
    files.retain(|id, _| numbered.is_some_and(|ids| ids.contains_key(id.as_str())));
}

/// What the vanilla data and the packs have, for the checks.
struct Data<'a> {
    /// The entries of each registry, by the folder of its tags.
    entries: &'a BTreeMap<String, BTreeMap<String, i32>>,
    content: &'a Content,
    /// The values of each property of each block.
    states: BTreeMap<(String, String), BTreeSet<String>>,
}

impl Known for Data<'_> {
    fn entry(&self, registry: &str, id: &str) -> bool {
        let ids = self.entries.get(registry);
        ids.is_some_and(|ids| ids.contains_key(id))
    }

    fn tag(&self, registry: &str, tag: &str) -> bool {
        self.content.tags.members(registry, tag).is_some()
    }

    fn property(&self, block: &str, name: &str, value: &str) -> bool {
        let values = self.states.get(&(block.to_owned(), name.to_owned()));
        values.is_some_and(|values| values.contains(value))
    }
}

/// The values that each property of each block can have.
fn states(blocks: &BlockRegistry) -> anyhow::Result<BTreeMap<(String, String), BTreeSet<String>>> {
    let mut out = BTreeMap::<_, BTreeSet<String>>::new();
    for id in 0..u32::try_from(blocks.state_count())? {
        let (Some(block), Some(state)) = (blocks.block_name(id), blocks.state(id)) else {
            continue;
        };
        for (name, value) in state.pairs() {
            let key = (block.to_owned(), name.to_owned());
            out.entry(key).or_default().insert(value.to_owned());
        }
    }
    Ok(out)
}

/// Puts the candidates that pass the checks after vanilla's entries in `sync`, with their
/// data, and gives the others.
pub(super) fn add(
    candidates: Vec<Candidate>,
    sync: &mut RegistrySync,
    entries: &BTreeMap<String, BTreeMap<String, i32>>,
    content: &Content,
    blocks: &BlockRegistry,
) -> anyhow::Result<Vec<Refused>> {
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let data = Data {
        entries,
        content,
        states: states(blocks)?,
    };
    let added = orewyn_registry::load(candidates, &data);
    for (registry, new) in added.entries {
        let name = format!("minecraft:{registry}");
        let Some((_, names)) = sync.registries.iter_mut().find(|(n, _)| *n == name) else {
            continue;
        };
        for (id, data) in new {
            names.push(id.clone());
            sync.data.insert((name.clone(), id), data);
        }
    }
    Ok(added.refused)
}
