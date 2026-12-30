//! The smelting recipes, for `furnace_smelt`.

use std::collections::BTreeMap;

use orewyn_datapack::Content;
use serde_json::Value;

use super::{Registry, Tags};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::json;

/// The inputs of a smelting recipe, and the result item and count.
type Smelted = (Vec<Id>, (Id, i32));

#[derive(Debug)]
pub(crate) struct Smelting {
    /// Input item to result item and count. The first recipe in ID order wins.
    results: BTreeMap<Id, (Id, i32)>,
}

impl Smelting {
    /// The smelting recipes of `content`. A recipe of a pack that cannot be read is left
    /// out; the crafting part names it in the log.
    pub(crate) fn of(content: &Content, tags: &Tags) -> Result<Self, LootError> {
        let mut results = BTreeMap::new();
        for (name, document) in &content.recipes {
            let json = document
                .json()
                .map_err(|e| LootError::invalid(name, e.to_string()))?;
            match smelting(name, &json, tags) {
                Ok(Some((inputs, output))) => {
                    for input in inputs {
                        results.entry(input).or_insert_with(|| output.clone());
                    }
                }
                Ok(None) => {}
                Err(_) if document.pack => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Self { results })
    }

    pub(crate) fn result(&self, input: &Id) -> Option<&(Id, i32)> {
        self.results.get(input)
    }
}

/// The inputs and the output of a smelting recipe; `None` for another recipe.
fn smelting(name: &str, file: &Value, tags: &Tags) -> Result<Option<Smelted>, LootError> {
    if file.get("type").and_then(Value::as_str) != Some("minecraft:smelting") {
        return Ok(None);
    }
    let missing = || LootError::invalid(name, "a recipe without ingredient or result");
    let ingredient = file.get("ingredient").ok_or_else(missing)?;
    let result = file.get("result").ok_or_else(missing)?;
    let item = result.get("id").ok_or_else(missing)?;
    let item = id(json::string(item, name)?);
    let count = result.get("count").map(|c| json::int(c, name));
    let output = (item, count.transpose()?.unwrap_or(1));
    let inputs = tags.members(Registry::Item, ingredient, name)?;
    Ok(Some((inputs, output)))
}
