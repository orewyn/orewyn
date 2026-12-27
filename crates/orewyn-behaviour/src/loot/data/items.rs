//! The default components of items that loot functions depend on.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use super::{key, read_folder};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Components, Id, ItemStack};

#[derive(Debug)]
struct Info {
    name: Id,
    defaults: Components,
    max_stack: i32,
    max_damage: Option<i32>,
    enchantable: Option<i32>,
}

#[derive(Debug)]
pub(crate) struct Items {
    /// By [`key`] of the name.
    items: BTreeMap<u64, Info>,
}

impl Items {
    pub(crate) fn load(vanilla_dir: &Path) -> Result<Self, LootError> {
        let files = read_folder(&vanilla_dir.join("reports/items"))?;
        let mut items = BTreeMap::new();
        for (name, file) in files {
            let info = info(Id::clone(&name), &file);
            if items.insert(key(&name), info).is_some() {
                return Err(LootError::invalid(&name, "two items share a lookup key"));
            }
        }
        Ok(Self { items })
    }

    fn get(&self, item: &str) -> Option<&Info> {
        let found = self.items.get(&key(item));
        found.filter(|info| *info.name == *item)
    }

    pub(crate) fn contains(&self, item: &str) -> bool {
        self.get(item).is_some()
    }

    /// Drops the components that equal the item's default, so the stack holds
    /// only its changes, as vanilla's component patch does.
    pub(crate) fn strip_defaults(&self, stack: &mut ItemStack) {
        if stack.components.is_empty() {
            return;
        }
        if let Some(info) = self.get(&stack.item) {
            stack
                .components
                .retain(|key, value| info.defaults.get(key) != Some(value));
        }
    }

    pub(crate) fn max_stack(&self, stack: &ItemStack) -> i32 {
        self.get(&stack.item).map_or(64, |i| i.max_stack)
    }

    /// The durability of the item, when it can be damaged.
    pub(crate) fn max_damage(&self, stack: &ItemStack) -> Option<i32> {
        let info = self.get(&stack.item)?;
        info.max_damage.filter(|_| !stack.is_empty())
    }

    pub(crate) fn enchantability(&self, stack: &ItemStack) -> Option<i32> {
        let info = self.get(&stack.item)?;
        info.enchantable.filter(|_| !stack.is_empty())
    }
}

fn info(name: Id, file: &Value) -> Info {
    let component = |key: &str| file.get("components").and_then(|c| c.get(key));
    let number = |value: Option<&Value>| {
        value
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
    };
    let enchantable = component("minecraft:enchantable").and_then(|e| e.get("value"));
    let defaults = file.get("components").and_then(Value::as_object);
    let defaults = defaults.into_iter().flatten();
    Info {
        name,
        defaults: defaults
            .map(|(k, v)| (Id::from(k.as_str()), Arc::new(v.clone())))
            .collect(),
        max_stack: number(component("minecraft:max_stack_size")).unwrap_or(1),
        max_damage: number(component("minecraft:max_damage")),
        enchantable: number(enchantable),
    }
}
