//! The smelting recipes, for `furnace_smelt`.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::{Registry, Tags, read_folder};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::json;

#[derive(Debug)]
pub(crate) struct Smelting {
    /// Input item to result item and count. The first recipe in ID order wins.
    results: BTreeMap<Id, (Id, i32)>,
}

impl Smelting {
    pub(crate) fn load(vanilla_dir: &Path, tags: &Tags) -> Result<Self, LootError> {
        let files = read_folder(&vanilla_dir.join("data/minecraft/recipe"))?;
        let mut results = BTreeMap::new();
        for (name, file) in files {
            if file.get("type").and_then(Value::as_str) != Some("minecraft:smelting") {
                continue;
            }
            let missing = || LootError::invalid(&name, "a recipe without ingredient or result");
            let ingredient = file.get("ingredient").ok_or_else(missing)?;
            let result = file.get("result").ok_or_else(missing)?;
            let item = result.get("id").ok_or_else(missing)?;
            let item = id(json::string(item, &name)?);
            let count = result.get("count").map(|c| json::int(c, &name));
            let output = (item, count.transpose()?.unwrap_or(1));
            for input in tags.members(Registry::Item, ingredient, &name)? {
                results.entry(input).or_insert_with(|| output.clone());
            }
        }
        Ok(Self { results })
    }

    pub(crate) fn result(&self, input: &Id) -> Option<&(Id, i32)> {
        self.results.get(input)
    }
}
