//! The crafting and cooking recipes of the data.
//!
//! `ponytail:` shaped, shapeless and cooking recipes. The dyeing that keeps components
//! (`crafting_transmute`), the special crafting recipes, campfire cooking, stonecutting and
//! smithing are left out. Upgrade path: a kind of `Recipes` for each.

use std::path::Path;

use anyhow::Context as _;
use orewyn_model::item::{Cooking, CookingKind, Ingredient, ItemTable, Recipes, Shaped, Shapeless};
use serde_json::Value;

use super::{Tags, json};

struct Reader<'a> {
    items: &'a ItemTable,
    tags: &'a Tags,
}

impl Reader<'_> {
    fn ingredient(&self, value: &Value) -> anyhow::Result<Ingredient> {
        let names = self.tags.expand(value)?;
        Ok(names
            .iter()
            .filter_map(|n| Some(self.items.get(n)?.id))
            .collect())
    }

    fn result(&self, recipe: &Value) -> anyhow::Result<(i32, u8)> {
        let result = recipe.get("result").context("no result")?;
        let name = result.get("id").and_then(Value::as_str);
        let item = self.items.get(name.context("a result has no ID")?);
        let count = result.get("count").and_then(Value::as_u64).unwrap_or(1);
        Ok((item.context("an unknown result")?.id, u8::try_from(count)?))
    }

    fn shaped(&self, recipe: &Value) -> anyhow::Result<Shaped> {
        let key = recipe.get("key").context("no key")?;
        let rows = recipe.get("pattern").and_then(Value::as_array);
        let rows: Vec<&str> = rows
            .context("no pattern")?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let width = rows.first().map_or(0, |r| r.chars().count());
        let pattern = rows
            .iter()
            .flat_map(|r| r.chars())
            .map(|c| match c {
                ' ' => Ok(None),
                c => {
                    let value = key.get(c.to_string()).context("a letter without a key")?;
                    self.ingredient(value).map(Some)
                }
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Shaped {
            width,
            pattern,
            result: self.result(recipe)?,
        })
    }

    fn shapeless(&self, recipe: &Value) -> anyhow::Result<Shapeless> {
        let list = recipe.get("ingredients").and_then(Value::as_array);
        let ingredients = list.context("no ingredients")?.iter();
        Ok(Shapeless {
            ingredients: ingredients
                .map(|i| self.ingredient(i))
                .collect::<anyhow::Result<_>>()?,
            result: self.result(recipe)?,
        })
    }

    fn cooking(&self, out: &mut Recipes, kind: CookingKind, recipe: &Value) -> anyhow::Result<()> {
        let default = if kind == CookingKind::Smelting {
            200
        } else {
            100
        };
        let time = recipe.get("cookingtime").and_then(Value::as_u64);
        let cooking = Cooking {
            result: self.result(recipe)?.0,
            time: u16::try_from(time.unwrap_or(default))?,
        };
        let input = recipe.get("ingredient").context("no ingredient")?;
        for item in self.ingredient(input)? {
            out.cooking.insert((kind, item), cooking);
        }
        Ok(())
    }
}

pub(super) fn load(version: &Path, items: &ItemTable, tags: &Tags) -> anyhow::Result<Recipes> {
    let dir = version.join("data/minecraft/recipe");
    let mut files = std::fs::read_dir(&dir)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", dir.display()))?
        .map(|e| Ok(e?.path()))
        .collect::<anyhow::Result<Vec<_>>>()?;
    files.retain(|f| f.extension().is_some_and(|e| e == "json"));
    // The order of the names, so that two recipes of one pattern always give the same one.
    files.sort();
    let reader = Reader { items, tags };
    let mut out = Recipes::default();
    for file in files {
        let recipe = json(&file)?;
        let what = || file.display().to_string();
        match recipe.get("type").and_then(Value::as_str) {
            Some("minecraft:crafting_shaped") => {
                out.shaped.push(reader.shaped(&recipe).with_context(what)?);
            }
            Some("minecraft:crafting_shapeless") => {
                out.shapeless
                    .push(reader.shapeless(&recipe).with_context(what)?);
            }
            Some("minecraft:smelting") => reader
                .cooking(&mut out, CookingKind::Smelting, &recipe)
                .with_context(what)?,
            Some("minecraft:blasting") => reader
                .cooking(&mut out, CookingKind::Blasting, &recipe)
                .with_context(what)?,
            Some("minecraft:smoking") => reader
                .cooking(&mut out, CookingKind::Smoking, &recipe)
                .with_context(what)?,
            _ => {}
        }
    }
    Ok(out)
}
