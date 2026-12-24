//! `ItemPredicate`.

use serde_json::Value;

use crate::vanilla::loot::data::{LootData, Registry};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, ItemStack};
use crate::vanilla::loot::json::{self, Fields};

/// One entry of `minecraft:enchantments`.
#[derive(Clone, Debug)]
struct Enchanted {
    ids: Option<Vec<Id>>,
    min: i32,
    max: i32,
}

#[derive(Clone, Debug)]
pub(crate) struct ItemPredicate {
    items: Option<Vec<Id>>,
    enchantments: Vec<Enchanted>,
    map_id: bool,
}

impl ItemPredicate {
    pub(crate) fn parse(value: &Value, data: &LootData, at: &str) -> Result<Self, LootError> {
        let mut fields = Fields::new(value, at)?;
        let items = fields.take("items");
        let items = items
            .map(|v| data.tags.members(Registry::Item, v, at))
            .transpose()?;
        let mut out = Self {
            items,
            enchantments: Vec::new(),
            map_id: false,
        };
        if let Some(predicates) = fields.take("predicates") {
            let mut predicates = Fields::new(predicates, at)?;
            out.map_id = predicates.take("minecraft:map_id").is_some();
            if let Some(list) = predicates.take("minecraft:enchantments") {
                for entry in json::array(list, at)? {
                    out.enchantments.push(enchanted(entry, data, at)?);
                }
            }
            predicates.finish()?;
        }
        fields.finish()?;
        Ok(out)
    }

    pub(crate) fn test(&self, stack: &ItemStack) -> bool {
        let item_fits = self
            .items
            .as_ref()
            .is_none_or(|i| !stack.is_empty() && i.contains(&stack.item));
        let map_fits = !self.map_id || stack.components.contains_key("minecraft:map_id");
        item_fits && map_fits && self.enchantments.iter().all(|e| e.test(stack))
    }
}

impl Enchanted {
    fn test(&self, stack: &ItemStack) -> bool {
        let Some(levels) = stack.components.get("minecraft:enchantments") else {
            return false;
        };
        let Some(levels) = levels.as_object() else {
            return false;
        };
        let in_range = |level: &Value| {
            let level = level.as_i64().unwrap_or(0);
            level >= i64::from(self.min) && level <= i64::from(self.max)
        };
        match &self.ids {
            Some(ids) => ids.iter().any(|id| levels.get(&**id).is_some_and(in_range)),
            None => levels.values().any(in_range),
        }
    }
}

fn enchanted(value: &Value, data: &LootData, at: &str) -> Result<Enchanted, LootError> {
    let mut fields = Fields::new(value, at)?;
    let ids = fields.take("enchantments");
    let ids = ids
        .map(|v| data.tags.members(Registry::Enchantment, v, at))
        .transpose()?;
    let (mut min, mut max) = (i32::MIN, i32::MAX);
    if let Some(levels) = fields.take("levels") {
        let mut levels = Fields::new(levels, at)?;
        min = levels.int("min", min)?;
        max = levels.int("max", max)?;
        levels.finish()?;
    }
    fields.finish()?;
    Ok(Enchanted { ids, min, max })
}
