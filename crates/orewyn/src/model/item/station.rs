//! What the crafting grid and the stations make that no plain recipe says.

use std::fmt::Debug;

use super::{Ingredient, ItemStack};

/// What a crafting grid makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The stack in the output slot.
    pub stack: ItemStack,
    /// The places of the grid whose item stays, such as the banner that was copied.
    pub keep: Vec<usize>,
}

impl From<ItemStack> for Made {
    fn from(stack: ItemStack) -> Self {
        Self {
            stack,
            keep: Vec::new(),
        }
    }
}

/// A recipe that reads the components of what it takes, so storage, which reads them, does
/// it.
pub trait SpecialRecipe: Debug + Send + Sync {
    /// What the grid makes, or nothing. `grid` holds the stacks row by row, `width` wide.
    fn craft(&self, grid: &[Option<&ItemStack>], width: usize) -> Option<Made>;
}

/// A recipe of the stonecutter: one item in, the chosen result out.
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    /// The items that it takes.
    pub input: Ingredient,
    /// What is made.
    pub result: ItemStack,
}

/// The recipes of the instance with the edits of its plugins
/// ([ADR i0445](../../../../../docs/adr/i0445-plugins-edit-recipes.md)).
pub trait RecipeEdits: Debug + Send + Sync {
    /// Adds or replaces the recipe `id` for `plugin`.
    ///
    /// # Errors
    ///
    /// The ID or the JSON is not one of a recipe that the instance can do, or the plugin keeps
    /// too many edits.
    fn add(&self, plugin: &str, id: &str, json: &str) -> Result<(), String>;

    /// Removes the vanilla recipe `id` for `plugin`.
    ///
    /// # Errors
    ///
    /// There is no such recipe, or the plugin keeps too many edits.
    fn remove(&self, plugin: &str, id: &str) -> Result<(), String>;

    /// Drops the edits of `plugin`.
    fn forget(&self, plugin: &str);

    /// The recipes as they are now, if an edit changed them since the last call.
    fn take(&self) -> Option<super::Recipes>;
}
