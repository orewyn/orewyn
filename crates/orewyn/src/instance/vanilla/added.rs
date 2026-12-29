//! The registry entries that the data packs add, which clients get after vanilla's
//! ([ADR-2615](../../../../../docs/adr/ADR-2615-plugins-add-registry-entries-as-data.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use orewyn_datapack::{Content, Packs};
use orewyn_registry::{Candidate, Known, REGISTRIES};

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

fn left_out(registry: &str, id: &str, why: &str) {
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
fn states(data_dir: &Path) -> anyhow::Result<BTreeMap<(String, String), BTreeSet<String>>> {
    let blocks = super::read_blocks(data_dir)?;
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
/// data. The others are named in the log.
pub(super) fn add(
    candidates: Vec<Candidate>,
    sync: &mut RegistrySync,
    entries: &BTreeMap<String, BTreeMap<String, i32>>,
    content: &Content,
    data_dir: &Path,
) -> anyhow::Result<()> {
    if candidates.is_empty() {
        return Ok(());
    }
    let data = Data {
        entries,
        content,
        states: states(data_dir)?,
    };
    let added = orewyn_registry::load(candidates, &data);
    for refused in &added.refused {
        left_out(&refused.registry, &refused.id, &refused.why);
    }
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
    Ok(())
}
