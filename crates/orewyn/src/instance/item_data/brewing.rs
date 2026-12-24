//! The recipes of the brewing stand.

use crate::model::item::{BrewingRecipe, PotionIngredient, Recipes};
use anyhow::Context as _;
use serde_json::Value;

use super::recipes::Reader;

impl Reader<'_> {
    /// `{"item": ..}`, with `potion_contents.potions` as one potion or a list.
    fn potion_ingredient(&self, recipe: &Value, key: &str) -> anyhow::Result<PotionIngredient> {
        let side = recipe.get(key).with_context(|| format!("no {key}"))?;
        let name = side.get("item").and_then(Value::as_str);
        let item = self.items.get(name.context("no item")?);
        let potions = side
            .get("potion_contents")
            .map(|c| {
                let all = c.get("potions").context("no potions")?;
                let all = all
                    .as_array()
                    .map_or_else(|| vec![all], |a| a.iter().collect());
                all.into_iter()
                    .map(|p| {
                        let p = p.as_str().context("a potion is no string")?;
                        anyhow::ensure!(!p.starts_with('#'), "potion tags are not read");
                        Ok(p.to_owned())
                    })
                    .collect::<anyhow::Result<Vec<_>>>()
            })
            .transpose()?;
        Ok(PotionIngredient {
            item: item.context("an unknown item")?.id,
            potions,
        })
    }

    pub(super) fn brewing(&self, out: &mut Recipes, recipe: &Value) -> anyhow::Result<()> {
        out.brewing.add(BrewingRecipe {
            input: self.potion_ingredient(recipe, "input")?,
            reagent: self.potion_ingredient(recipe, "reagent")?,
            result: self.item_stack(recipe.get("output").context("no output")?)?,
        });
        Ok(())
    }
}
