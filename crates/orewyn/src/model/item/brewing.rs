//! The brewing recipes, as a brewing stand matches them.

use super::{Ingredient, ItemStack};

/// One side of a brewing recipe: an item, and the potions that it may hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PotionIngredient {
    /// The item, by registry ID.
    pub item: i32,
    /// The potions, such as `minecraft:awkward`; `None` for any stack of the item.
    pub potions: Option<Vec<String>>,
}

/// What a brewing stand makes of the bottle and the ingredient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrewingRecipe {
    /// The bottle.
    pub input: PotionIngredient,
    /// The ingredient.
    pub reagent: PotionIngredient,
    /// What the bottle becomes.
    pub result: ItemStack,
}

/// Every brewing recipe, with the items that the slots of a stand take.
#[derive(Debug, Clone, Default)]
pub struct Brewing {
    recipes: Vec<BrewingRecipe>,
    inputs: Ingredient,
    reagents: Ingredient,
}

impl Brewing {
    /// Adds one recipe.
    pub fn add(&mut self, recipe: BrewingRecipe) {
        self.inputs.insert(recipe.input.item);
        self.reagents.insert(recipe.reagent.item);
        self.recipes.push(recipe);
    }

    /// Items that the bottle slots take besides the inputs of recipes.
    pub fn accept_inputs(&mut self, items: impl IntoIterator<Item = i32>) {
        self.inputs.extend(items);
    }

    /// Whether a bottle slot takes the item.
    #[must_use]
    pub fn takes_input(&self, item: i32) -> bool {
        self.inputs.contains(&item)
    }

    /// Whether the ingredient slot takes the item.
    #[must_use]
    pub fn takes_reagent(&self, item: i32) -> bool {
        self.reagents.contains(&item)
    }

    /// What `input` becomes with `reagent`; `potion` reads the potion of a stack.
    #[must_use]
    pub fn mix(
        &self,
        input: &ItemStack,
        reagent: &ItemStack,
        potion: impl Fn(&ItemStack) -> Option<String>,
    ) -> Option<&ItemStack> {
        let fits = |side: &PotionIngredient, stack: &ItemStack| {
            side.item == stack.kind.id
                && side
                    .potions
                    .as_ref()
                    .is_none_or(|all| potion(stack).is_some_and(|p| all.contains(&p)))
        };
        self.recipes
            .iter()
            .find(|r| fits(&r.input, input) && fits(&r.reagent, reagent))
            .map(|r| &r.result)
    }
}
