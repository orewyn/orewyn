//! The recipes that the recipe book shows, from the same files as [`super::recipes`].

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::item::{BookCategory, BookKind, BookRecipe, Heat, Ingredient, Look};
use anyhow::Context as _;
use serde_json::Value;

use super::recipes::Reader;

/// The place of the potion among the nine of an imbue recipe: the middle.
const POTION: usize = 4;

/// The groups of the recipes, numbered as they first appear.
#[derive(Default)]
pub(super) struct Groups(BTreeMap<String, u32>);

impl Groups {
    fn number(&mut self, name: &str) -> u32 {
        let next = u32::try_from(self.0.len()).unwrap_or(u32::MAX);
        *self.0.entry(name.to_owned()).or_insert(next)
    }
}

/// The book and the tab of a recipe type, `None` for one that no book shows.
fn tab(kind: &str, category: &str) -> Option<(BookKind, BookCategory)> {
    use BookCategory as C;
    Some(match kind {
        "minecraft:crafting_shaped"
        | "minecraft:crafting_shapeless"
        | "minecraft:crafting_transmute"
        | "minecraft:crafting_dye"
        | "minecraft:crafting_imbue" => (
            BookKind::Crafting,
            match category {
                "building" => C::CraftingBuildingBlocks,
                "redstone" => C::CraftingRedstone,
                "equipment" => C::CraftingEquipment,
                _ => C::CraftingMisc,
            },
        ),
        "minecraft:smelting" => (
            BookKind::Furnace,
            match category {
                "food" => C::FurnaceFood,
                "blocks" => C::FurnaceBlocks,
                _ => C::FurnaceMisc,
            },
        ),
        "minecraft:blasting" => (
            BookKind::BlastFurnace,
            match category {
                "blocks" => C::BlastFurnaceBlocks,
                _ => C::BlastFurnaceMisc,
            },
        ),
        "minecraft:smoking" => (BookKind::Smoker, C::SmokerFood),
        _ => return None,
    })
}

impl Reader<'_> {
    fn places(&self, kind: &str, recipe: &Value) -> anyhow::Result<Vec<Option<Ingredient>>> {
        let part = |key: &str| {
            let value = recipe.get(key).with_context(|| format!("no {key}"))?;
            self.ingredient(value).map(Some)
        };
        Ok(match kind {
            "minecraft:crafting_shapeless" => {
                let all = self.shapeless(recipe)?.ingredients;
                all.into_iter().map(Some).collect()
            }
            "minecraft:crafting_transmute" => vec![part("input")?, part("material")?],
            "minecraft:crafting_dye" => vec![part("target")?, part("dye")?],
            "minecraft:crafting_imbue" => {
                let mut places = vec![part("material")?; 9];
                if let Some(middle) = places.get_mut(POTION) {
                    *middle = part("source")?;
                }
                places
            }
            _ => vec![part("ingredient")?],
        })
    }

    /// The book's entry for a recipe, if a book shows its type.
    pub(super) fn book(
        &self,
        groups: &mut Groups,
        id: &str,
        recipe: &Value,
    ) -> anyhow::Result<Option<BookRecipe>> {
        let text = |key: &str| recipe.get(key).and_then(Value::as_str);
        let kind = text("type").context("a recipe has no type")?;
        let Some((book, category)) = tab(kind, text("category").unwrap_or_default()) else {
            return Ok(None);
        };
        let look = match kind {
            "minecraft:crafting_dye" => Look::Dyed,
            "minecraft:crafting_imbue" => Look::Potion { source: POTION },
            _ => Look::Plain,
        };
        let heat = if book == BookKind::Crafting {
            None
        } else {
            let fallback = if book == BookKind::Furnace { 200 } else { 100 };
            let time = recipe.get("cookingtime").and_then(Value::as_u64);
            let experience = recipe.get("experience").and_then(Value::as_f64);
            #[expect(clippy::cast_possible_truncation, reason = "vanilla reads a float")]
            Some(Heat {
                time: u16::try_from(time.unwrap_or(fallback))?,
                experience: experience.unwrap_or(0.0) as f32,
            })
        };
        let notification = recipe.get("show_notification").and_then(Value::as_bool);
        let station = match book {
            BookKind::Crafting => "minecraft:crafting_table",
            BookKind::Furnace => "minecraft:furnace",
            BookKind::BlastFurnace => "minecraft:blast_furnace",
            BookKind::Smoker => "minecraft:smoker",
        };
        let station = self.items.get(station).context("no station item")?.id;
        // A shaped recipe is read once for both, as its ingredients take the longest.
        let (ingredients, shape) = if kind == "minecraft:crafting_shaped" {
            let shaped = self.shaped(recipe)?;
            let height = shaped.pattern.len() / shaped.width.max(1);
            let shape = (u8::try_from(shaped.width)?, u8::try_from(height)?);
            (shaped.pattern, Some(shape))
        } else {
            let imbue = (kind == "minecraft:crafting_imbue").then_some((3, 3));
            (self.places(kind, recipe)?, imbue)
        };
        // A transmute without a result item keeps its input's.
        let named = recipe.get("result").and_then(|r| r.get("id")).is_some();
        let (item, count) = if named {
            self.result(recipe)?
        } else {
            let input = ingredients.first().and_then(Option::as_ref);
            (*input.and_then(|i| i.first()).context("no input item")?, 1)
        };
        // ponytail: a transmute that takes several materials, such as map cloning, lists only
        // the smallest number of them; vanilla has one entry for each. Upgrade path: an
        // entry for each count.
        let added = recipe
            .get("add_material_count_to_result")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let result = (item, count.saturating_add(u8::from(added)));
        Ok(Some(BookRecipe {
            station,
            name: Arc::from(id),
            kind: book,
            category,
            group: text("group").map(|g| groups.number(g)),
            notification: notification.unwrap_or(true),
            shape,
            ingredients,
            result,
            look,
            heat,
        }))
    }
}
