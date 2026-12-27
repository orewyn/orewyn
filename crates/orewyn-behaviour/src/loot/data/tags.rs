//! The tags that loot names, in the order of their files.

use std::collections::BTreeMap;

use serde_json::Value;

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
    pub(crate) fn of(all: &orewyn_datapack::Tags) -> Self {
        let mut tags = BTreeMap::new();
        for (registry, folder) in REGISTRIES {
            for (name, members) in all.of(folder) {
                let members = members.iter().map(|m| id(m)).collect();
                tags.insert((registry, id(name)), members);
            }
        }
        Self { tags }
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

    /// The bytes that the lists of the tags that `value` names take.
    pub(crate) fn cost(&self, value: &Value) -> usize {
        match value {
            Value::String(name) => name.strip_prefix('#').map_or(0, |tag| {
                let tag = id(tag);
                let named = REGISTRIES.iter();
                let named = named.filter_map(|(r, _)| self.tags.get(&(*r, Id::clone(&tag))));
                let most = named.map(Vec::len).max().unwrap_or(0);
                most.saturating_mul(size_of::<Id>())
            }),
            Value::Array(list) => list.iter().map(|v| self.cost(v)).sum(),
            Value::Object(map) => map.values().map(|v| self.cost(v)).sum(),
            _ => 0,
        }
    }

    pub(crate) fn tag(&self, registry: Registry, tag: &Id, at: &str) -> Result<&[Id], LootError> {
        let found = self.tags.get(&(registry, Id::clone(tag)));
        found
            .map(Vec::as_slice)
            .ok_or_else(|| LootError::invalid(at, format!("unknown {registry:?} tag `{tag}`")))
    }
}
