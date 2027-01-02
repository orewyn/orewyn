//! The tags that loot names, in the order of their files.

use orewyn_datapack::{RegistryTags, Tag};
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

/// The shared tags of [`REGISTRIES`], in their order.
#[derive(Debug)]
pub(crate) struct Tags {
    tags: [(Registry, RegistryTags); 6],
}

impl Tags {
    pub(crate) fn of(all: &orewyn_datapack::Tags) -> Self {
        Self {
            tags: REGISTRIES.map(|(registry, folder)| (registry, all.registry(folder))),
        }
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
                let named = self.tags.iter().filter_map(|(_, t)| t.get(&tag));
                let most = named.map(|t| t.members().len()).max().unwrap_or(0);
                most.saturating_mul(size_of::<Id>())
            }),
            Value::Array(list) => list.iter().map(|v| self.cost(v)).sum(),
            Value::Object(map) => map.values().map(|v| self.cost(v)).sum(),
            _ => 0,
        }
    }

    pub(crate) fn tag(&self, registry: Registry, tag: &Id, at: &str) -> Result<&[Id], LootError> {
        let of = self.tags.iter().find(|(r, _)| *r == registry);
        let found = of.and_then(|(_, tags)| tags.get(tag));
        found
            .map(Tag::members)
            .ok_or_else(|| LootError::invalid(at, format!("unknown {registry:?} tag `{tag}`")))
    }
}
