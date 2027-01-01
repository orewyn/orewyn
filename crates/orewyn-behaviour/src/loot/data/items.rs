//! The default components of items that loot functions depend on.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{key, read_folder};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::ItemStack;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Info {
    name: Box<str>,
    /// The default components, as places in [`Items::components`].
    defaults: Box<[u32]>,
    max_stack: i32,
    max_damage: Option<i32>,
    enchantable: Option<i32>,
}

/// What loot knows of each item, from the item reports of vanilla.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Items {
    /// By [`key`] of the name.
    by_name: BTreeMap<u64, Info>,
    /// Each default component that some item has, once: the place of its ID in
    /// [`Items::names`] and its value as JSON text. As trees of JSON values, one for each
    /// item, they took 6 MB.
    components: Box<[(u32, Box<str>)]>,
    /// The IDs of the components.
    names: Box<[Box<str>]>,
}

impl Items {
    /// The items under `vanilla_dir`, which is `data/vanilla/<version>`.
    ///
    /// # Errors
    /// When the item reports are missing or have an unexpected shape.
    pub fn load(vanilla_dir: &Path) -> Result<Self, LootError> {
        let files = read_folder(&vanilla_dir.join("reports/items"))?;
        let mut by_name = BTreeMap::new();
        let mut pool = Pool::default();
        for (name, file) in files {
            let info = info(&name, &file, &mut pool)?;
            if by_name.insert(key(&name), info).is_some() {
                return Err(LootError::invalid(&name, "two items share a lookup key"));
            }
        }
        Ok(Self {
            by_name,
            components: pool.components.into_boxed_slice(),
            names: pool.names.into_boxed_slice(),
        })
    }

    fn get(&self, item: &str) -> Option<&Info> {
        let found = self.by_name.get(&key(item));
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
                .retain(|key, value| !self.is_default(info, key, value));
        }
    }

    fn is_default(&self, info: &Info, key: &str, value: &Value) -> bool {
        let defaults = info.defaults.iter();
        let mut defaults = defaults.filter_map(|at| self.components.get(*at as usize));
        let named = |at: u32| self.names.get(at as usize).is_some_and(|id| **id == *key);
        let text = defaults.find(|(id, _)| named(*id)).map(|(_, text)| text);
        // Parsed to compare as values: the order of the keys of an object does not matter.
        text.is_some_and(|text| serde_json::from_str::<Value>(text).is_ok_and(|v| v == *value))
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

/// The default components of all items while they load.
#[derive(Default)]
struct Pool {
    components: Vec<(u32, Box<str>)>,
    places: BTreeMap<(u32, Box<str>), u32>,
    names: Vec<Box<str>>,
    ids: BTreeMap<Box<str>, u32>,
}

impl Pool {
    /// The place of the component `id` with `value`, added when no item had it yet.
    fn place(&mut self, id: &str, value: &Value) -> Option<u32> {
        let name = if let Some(&name) = self.ids.get(id) {
            name
        } else {
            let name = u32::try_from(self.names.len()).ok()?;
            self.names.push(id.into());
            self.ids.insert(id.into(), name);
            name
        };
        let component = (name, Box::<str>::from(value.to_string()));
        if let Some(&place) = self.places.get(&component) {
            return Some(place);
        }
        let place = u32::try_from(self.components.len()).ok()?;
        self.components.push(component.clone());
        self.places.insert(component, place);
        Some(place)
    }
}

fn info(name: &str, file: &Value, pool: &mut Pool) -> Result<Info, LootError> {
    let component = |key: &str| file.get("components").and_then(|c| c.get(key));
    let number = |value: Option<&Value>| {
        value
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
    };
    let enchantable = component("minecraft:enchantable").and_then(|e| e.get("value"));
    let defaults = file.get("components").and_then(Value::as_object);
    let defaults = defaults.into_iter().flatten();
    let defaults: Option<_> = defaults.map(|(k, v)| pool.place(k, v)).collect();
    let Some(defaults) = defaults else {
        return Err(LootError::invalid(name, "too many default components"));
    };
    Ok(Info {
        name: name.into(),
        defaults,
        max_stack: number(component("minecraft:max_stack_size")).unwrap_or(1),
        max_damage: number(component("minecraft:max_damage")),
        enchantable: number(enchantable),
    })
}
