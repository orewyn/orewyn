//! The crafting, cooking and stonecutting recipes of the data. A type that is neither built
//! nor listed in [`OF_PLUGINS`] is an error, so a new Minecraft version cannot add one unseen.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::item::{
    ContainerFormat, Cooking, CookingKind, Cut, Ingredient, ItemStack, ItemTable, Recipes, Shaped,
    Shapeless,
};
use anyhow::Context as _;
use serde_json::Value;

use super::Tags;
use super::load::Built;

/// The recipe types that the instance does not build, as a plugin answers their grids
/// ([ADR-3623](../../../../../docs/adr/ADR-3623-a-plugin-answers-a-crafting-grid-that-no-recipe-takes.md)).
const OF_PLUGINS: [&str; 1] = [
    // Zooming a map out reads its saved data.
    "minecraft:crafting_special_mapextending",
];

pub(super) struct Reader<'a> {
    pub(super) items: &'a ItemTable,
    pub(super) tags: &'a Tags<'a>,
    pub(super) format: &'a dyn ContainerFormat,
}

impl Reader<'_> {
    pub(super) fn ingredient(&self, value: &Value) -> anyhow::Result<Ingredient> {
        let names = self.tags.names(value)?;
        names
            .into_iter()
            .map(|n| {
                let item = self.items.get(n);
                Ok(item.with_context(|| format!("unknown item `{n}`"))?.id)
            })
            .collect()
    }

    pub(super) fn result(&self, recipe: &Value) -> anyhow::Result<(i32, u8)> {
        self.template(recipe.get("result").context("no result")?)
    }

    fn template(&self, result: &Value) -> anyhow::Result<(i32, u8)> {
        let name = result.get("id").and_then(Value::as_str);
        let item = self.items.get(name.context("a result has no ID")?);
        let count = result.get("count").and_then(Value::as_u64).unwrap_or(1);
        Ok((item.context("an unknown result")?.id, u8::try_from(count)?))
    }

    /// The result as the stack that a player gets, with the components that it names.
    pub(super) fn stack(&self, recipe: &Value) -> anyhow::Result<ItemStack> {
        self.item_stack(recipe.get("result").context("no result")?)
    }

    /// One stack in the form of a recipe's `result`.
    pub(super) fn item_stack(&self, result: &Value) -> anyhow::Result<ItemStack> {
        let (id, count) = self.template(result)?;
        let kind = self.items.by_id(id).context("an unknown result")?;
        match result.get("components") {
            Some(components) => self.format.loot_stack(
                self.items,
                &kind.name,
                count.into(),
                &components.to_string(),
            ),
            None => ItemStack::new(kind, count),
        }
        .context("a result that is no stack")
    }

    pub(super) fn shaped(&self, recipe: &Value) -> anyhow::Result<Shaped> {
        let key = recipe.get("key").context("no key")?;
        let rows = recipe.get("pattern").and_then(Value::as_array);
        let rows: Vec<&str> = rows
            .context("no pattern")?
            .iter()
            .filter_map(Value::as_str)
            .collect();
        // The empty rows and columns around the pattern are not part of it, as in vanilla.
        let empty = |r: &&str| r.chars().all(|c| c == ' ');
        let top = rows.iter().take_while(|r| empty(r)).count();
        let bottom = rows.len() - rows.iter().rev().take_while(|r| empty(r)).count();
        let rows = rows.get(top..bottom).context("an empty pattern")?;
        let used = |r: &&str| r.chars().position(|c| c != ' ');
        let left = rows.iter().filter_map(used).min().unwrap_or(0);
        let right = |r: &&str| {
            r.chars()
                .rev()
                .position(|c| c != ' ')
                .map(|p| r.chars().count() - p)
        };
        let width = rows.iter().filter_map(right).max().unwrap_or(0) - left;
        // Most letters stand in several places, so each is read once.
        let mut read = BTreeMap::new();
        let pattern = rows
            .iter()
            .flat_map(|r| {
                r.chars()
                    .skip(left)
                    .chain(std::iter::repeat(' '))
                    .take(width)
            })
            .map(|c| match c {
                ' ' => Ok(None),
                c => {
                    if let Some(ingredient) = read.get(&c) {
                        return Ok(Some(Ingredient::clone(ingredient)));
                    }
                    let value = key.get(c.to_string()).context("a letter without a key")?;
                    let ingredient = self.ingredient(value)?;
                    read.insert(c, ingredient.clone());
                    Ok(Some(ingredient))
                }
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Shaped {
            width,
            pattern,
            result: self.stack(recipe)?,
        })
    }

    pub(super) fn shapeless(&self, recipe: &Value) -> anyhow::Result<Shapeless> {
        let list = recipe.get("ingredients").and_then(Value::as_array);
        let ingredients = list.context("no ingredients")?.iter();
        Ok(Shapeless {
            ingredients: ingredients
                .map(|i| self.ingredient(i))
                .collect::<anyhow::Result<_>>()?,
            result: self.stack(recipe)?,
        })
    }

    fn cooking(
        &self,
        out: &mut Recipes,
        kind: CookingKind,
        id: &str,
        recipe: &Value,
    ) -> anyhow::Result<()> {
        let default = if kind == CookingKind::Smelting {
            200
        } else {
            100
        };
        let time = recipe.get("cookingtime").and_then(Value::as_u64);
        let cooking = Cooking {
            recipe: id.into(),
            result: self.stack(recipe)?,
            time: u16::try_from(time.unwrap_or(default))?,
        };
        let experience = recipe.get("experience").and_then(Value::as_f64);
        #[expect(clippy::cast_possible_truncation, reason = "vanilla reads a float")]
        out.experience.insert(
            Arc::clone(&cooking.recipe),
            experience.unwrap_or(0.0) as f32,
        );
        let input = recipe.get("ingredient").context("no ingredient")?;
        for item in self.ingredient(input)? {
            out.cooking.insert((kind, item), cooking.clone());
        }
        Ok(())
    }

    fn cut(&self, recipe: &Value) -> anyhow::Result<Cut> {
        let input = recipe.get("ingredient").context("no ingredient")?;
        Ok(Cut {
            input: self.ingredient(input)?,
            result: self.stack(recipe)?,
        })
    }

    /// Adds one recipe; `added` for a plugin's, which is tried before vanilla's.
    pub(super) fn add(
        &self,
        built: &mut Built,
        id: &str,
        recipe: &Value,
        added: bool,
    ) -> anyhow::Result<()> {
        let entry = self.book(&mut built.groups, id, recipe)?;
        built.book.extend(entry);
        let out = &mut built.recipes;
        let kind = recipe.get("type").and_then(Value::as_str);
        let cooking = match kind.context("a recipe has no type")? {
            "minecraft:crafting_shaped" => {
                let grids = if added {
                    &mut out.added.shaped
                } else {
                    &mut out.shaped
                };
                grids.push(self.shaped(recipe)?);
                return Ok(());
            }
            "minecraft:crafting_shapeless" => {
                let grids = if added {
                    &mut out.added.shapeless
                } else {
                    &mut out.shapeless
                };
                grids.push(self.shapeless(recipe)?);
                return Ok(());
            }
            "minecraft:stonecutting" => {
                built.cuts.push(self.cut(recipe)?);
                return Ok(());
            }
            "minecraft:smithing_transform" => {
                let smithing = self.smithing(id, recipe)?;
                let at = if added { 0 } else { out.smithing.len() };
                out.smithing.insert(at, smithing);
                return Ok(());
            }
            "minecraft:smithing_trim" => {
                out.smithing.push(self.trim(id, recipe)?);
                return Ok(());
            }
            "minecraft:brewing" => return self.brewing(out, recipe),
            "minecraft:smelting" => CookingKind::Smelting,
            "minecraft:blasting" => CookingKind::Blasting,
            "minecraft:smoking" => CookingKind::Smoking,
            "minecraft:campfire_cooking" => CookingKind::Campfire,
            other if OF_PLUGINS.contains(&other) => return Ok(()),
            other => {
                out.special.push((id.into(), self.special(other, recipe)?));
                return Ok(());
            }
        };
        self.cooking(out, cooking, id, recipe)
    }
}
