//! The parts of each enchantment that loot reads: costs, weight and what it fits.

use std::path::Path;

use serde_json::Value;

use super::{Registry, Tags, key, read_folder};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::Id;
use crate::vanilla::loot::json;

#[derive(Clone, Copy, Debug)]
struct Cost {
    base: i32,
    per_level_above_first: i32,
}

impl Cost {
    fn get(self, level: i32) -> i32 {
        self.base + self.per_level_above_first * (level - 1)
    }
}

#[derive(Debug)]
pub(crate) struct Enchantment {
    pub(crate) weight: i32,
    pub(crate) max_level: i32,
    pub(crate) anvil_cost: i32,
    min_cost: Cost,
    max_cost: Cost,
    // ponytail: sorted keys of item names. Upgrade path: numeric item IDs and bit
    // sets when a registry hands them out.
    supported: Vec<u64>,
    primary: Option<Vec<u64>>,
    exclusive: Vec<Id>,
    slots: Vec<String>,
}

impl Enchantment {
    /// `canEnchant`: the item supports the enchantment.
    pub(crate) fn supports(&self, item: u64) -> bool {
        self.supported.binary_search(&item).is_ok()
    }

    /// `isPrimaryItem`: the enchanting table may offer it for the item.
    pub(crate) fn is_primary(&self, item: u64) -> bool {
        let primary = self.primary.as_ref();
        self.supports(item) && primary.is_none_or(|p| p.binary_search(&item).is_ok())
    }

    /// The highest level whose cost window holds `cost`.
    pub(crate) fn level_for(&self, cost: i32) -> Option<i32> {
        let mut levels = (1..=self.max_level).rev();
        levels.find(|l| cost >= self.min_cost.get(*l) && cost <= self.max_cost.get(*l))
    }

    /// Whether an entity's slot `slot` activates the enchantment.
    pub(crate) fn matches_slot(&self, slot: &str) -> bool {
        self.slots.iter().any(|group| match group.as_str() {
            "any" => true,
            "hand" => matches!(slot, "mainhand" | "offhand"),
            "armor" => matches!(slot, "head" | "chest" | "legs" | "feet" | "body"),
            name => name == slot,
        })
    }
}

/// Every enchantment, addressed by its position in ID order, which is vanilla's
/// registry order.
#[derive(Debug)]
pub(crate) struct Enchantments {
    all: Vec<(Id, Enchantment)>,
}

impl Enchantments {
    pub(crate) fn load(vanilla_dir: &Path, tags: &Tags) -> Result<Self, LootError> {
        let mut files = read_folder(&vanilla_dir.join("data/minecraft/enchantment"))?;
        files.sort_by(|a, b| a.0.cmp(&b.0));
        let all = files.into_iter().map(|(name, file)| {
            let parsed = parse(&file, tags, &name)?;
            Ok((name, parsed))
        });
        Ok(Self {
            all: all.collect::<Result<_, LootError>>()?,
        })
    }

    pub(crate) fn index(&self, id: &str) -> Option<usize> {
        self.all.binary_search_by(|(name, _)| (**name).cmp(id)).ok()
    }

    pub(crate) fn get(&self, index: usize) -> Option<(&Id, &Enchantment)> {
        self.all.get(index).map(|(id, e)| (id, e))
    }

    pub(crate) fn len(&self) -> usize {
        self.all.len()
    }

    /// `areCompatible`, for positions.
    pub(crate) fn compatible(&self, a: usize, b: usize) -> bool {
        let (Some((a_id, first)), Some((b_id, second))) = (self.get(a), self.get(b)) else {
            return false;
        };
        a != b && !first.exclusive.contains(b_id) && !second.exclusive.contains(a_id)
    }
}

fn parse(file: &Value, tags: &Tags, at: &str) -> Result<Enchantment, LootError> {
    let get = |key: &str| {
        file.get(key)
            .ok_or_else(|| LootError::invalid(at, format!("no `{key}`")))
    };
    let number = |value: &Value| json::int(value, at);
    let cost = |key: &str| -> Result<Cost, LootError> {
        let value = get(key)?;
        let part = |name: &str| number(value.get(name).unwrap_or(&Value::Null));
        Ok(Cost {
            base: part("base")?,
            per_level_above_first: part("per_level_above_first")?,
        })
    };
    let items = |value: &Value| -> Result<Vec<u64>, LootError> {
        let names = tags.members(Registry::Item, value, at)?;
        let mut keys: Vec<u64> = names.iter().map(|n| key(n)).collect();
        keys.sort_unstable();
        Ok(keys)
    };
    let slots = json::array(get("slots")?, at)?;
    Ok(Enchantment {
        weight: number(get("weight")?)?,
        max_level: number(get("max_level")?)?,
        anvil_cost: number(get("anvil_cost")?)?,
        min_cost: cost("min_cost")?,
        max_cost: cost("max_cost")?,
        supported: items(get("supported_items")?)?,
        primary: file.get("primary_items").map(items).transpose()?,
        exclusive: file
            .get("exclusive_set")
            .map(|v| tags.members(Registry::Enchantment, v, at))
            .transpose()?
            .unwrap_or_default(),
        slots: slots
            .iter()
            .map(|s| json::string(s, at).map(str::to_owned))
            .collect::<Result<_, _>>()?,
    })
}
