//! Tags, expanded in file order as vanilla loads them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use super::read_folder;
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::json;

/// The registries whose tags loot names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Registry {
    Block,
    Item,
    EntityType,
    Enchantment,
    DamageType,
    Instrument,
}

const REGISTRIES: [(Registry, &str); 6] = [
    (Registry::Block, "block"),
    (Registry::Item, "item"),
    (Registry::EntityType, "entity_type"),
    (Registry::Enchantment, "enchantment"),
    (Registry::DamageType, "damage_type"),
    (Registry::Instrument, "instrument"),
];

#[derive(Debug)]
pub(crate) struct Tags {
    tags: BTreeMap<(Registry, Id), Vec<Id>>,
}

impl Tags {
    pub(crate) fn load(vanilla_dir: &Path) -> Result<Self, LootError> {
        let mut tags = BTreeMap::new();
        for (registry, folder) in REGISTRIES {
            let dir = vanilla_dir.join("data/minecraft/tags").join(folder);
            let files: BTreeMap<Id, Value> = read_folder(&dir)?.into_iter().collect();
            for name in files.keys() {
                let mut members = Vec::new();
                expand(&files, name, &mut BTreeSet::new(), &mut members)?;
                tags.insert((registry, Id::clone(name)), members);
            }
        }
        Ok(Self { tags })
    }

    /// The members named by `value`: `"#tag"`, `"id"` or a list of them.
    pub(crate) fn members(
        &self,
        registry: Registry,
        value: &Value,
        at: &str,
    ) -> Result<Vec<Id>, LootError> {
        if let Some(list) = value.as_array() {
            let mut out = Vec::new();
            for element in list {
                out.extend(self.members(registry, element, at)?);
            }
            return Ok(out);
        }
        let name = json::string(value, at)?;
        match name.strip_prefix('#') {
            Some(tag) => self.tag(registry, &id(tag), at).map(<[Id]>::to_vec),
            None => Ok(vec![id(name)]),
        }
    }

    pub(crate) fn tag(&self, registry: Registry, tag: &Id, at: &str) -> Result<&[Id], LootError> {
        let found = self.tags.get(&(registry, Id::clone(tag)));
        found
            .map(Vec::as_slice)
            .ok_or_else(|| LootError::invalid(at, format!("unknown {registry:?} tag `{tag}`")))
    }
}

/// Adds the members of `name` to `out`, nested tags in place and each once.
fn expand(
    files: &BTreeMap<Id, Value>,
    name: &Id,
    visiting: &mut BTreeSet<Id>,
    out: &mut Vec<Id>,
) -> Result<(), LootError> {
    if !visiting.insert(Id::clone(name)) {
        return Err(LootError::invalid(name, "a tag includes itself"));
    }
    let file = files
        .get(name)
        .ok_or_else(|| LootError::invalid(name, "unknown tag"))?;
    let values = file
        .get("values")
        .ok_or_else(|| LootError::invalid(name, "no `values`"))?;
    for value in json::array(values, name)? {
        // An entry is `"id"` or `{"id": "id", "required": false}`.
        let entry = json::string(value.get("id").unwrap_or(value), name)?;
        if let Some(tag) = entry.strip_prefix('#') {
            expand(files, &id(tag), visiting, out)?;
        } else if !out.iter().any(|m| **m == *entry) {
            out.push(id(entry));
        }
    }
    visiting.remove(name);
    Ok(())
}
