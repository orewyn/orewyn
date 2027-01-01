//! What the crafting grid and the stations make that no plain recipe says.

use std::fmt::Debug;
use std::sync::Arc;

use super::{Ingredient, ItemStack};

/// What a crafting grid makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The stack in the output slot.
    pub stack: ItemStack,
    /// The places of the grid whose item stays, such as the banner that was copied.
    pub keep: Vec<usize>,
    /// What stays in each filled place after a craft, where the answer says so; `None` keeps
    /// the rule of the item, such as the bucket of milk.
    pub left: Option<Vec<(usize, ItemStack)>>,
}

impl From<ItemStack> for Made {
    fn from(stack: ItemStack) -> Self {
        Self {
            stack,
            keep: Vec::new(),
            left: None,
        }
    }
}

/// A recipe that reads the components of what it takes, so storage, which reads them, does
/// it.
pub trait SpecialRecipe: Debug + Send + Sync {
    /// What the grid makes, or nothing. `grid` holds the stacks row by row, `width` wide.
    fn craft(&self, grid: &[Option<&ItemStack>], width: usize) -> Option<Made>;
}

/// What a client knows of a grindstone: what its two inputs take. A plugin says what comes
/// of them.
pub trait Grinding: Debug + Send + Sync {
    /// Whether a slot takes the stack.
    fn takes(&self, stack: &ItemStack) -> bool;
}

/// What a client knows of a loom: what its slots take, the patterns to choose from and the
/// limit of layers. A plugin says what is woven.
pub trait Weaving: Debug + Send + Sync {
    /// Whether the input slot `place` takes the stack: the banner, the dye, the pattern item.
    fn takes(&self, place: usize, stack: &ItemStack) -> bool;

    /// The patterns that can be chosen with this in the pattern slot, in the order that the
    /// client numbers them.
    fn patterns(&self, item: Option<&ItemStack>) -> &[Arc<str>];

    /// Whether the banner takes no more layers, so that the client offers no pattern.
    fn full(&self, banner: &ItemStack) -> bool;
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
/// ([ADR-0344](../../../../../docs/adr/ADR-0344-plugins-edit-recipes.md)).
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

    /// Turns on the vanilla recipes of the kind `kind` for `plugin`
    /// ([ADR-0709](../../../../../docs/adr/ADR-0709-a-plugin-turns-on-the-recipes-of-the-data.md)).
    ///
    /// # Errors
    ///
    /// The kind is not `crafting`, `stonecutting`, `smelting`, `blasting`, `smoking` or
    /// `campfire_cooking`.
    fn turn_on_vanilla(&self, plugin: &str, kind: &str) -> Result<(), String>;

    /// Drops the edits of `plugin`.
    fn forget(&self, plugin: &str);

    /// Takes what a reload of the data packs read, an `orewyn_datapack::Content`, which the
    /// edits lie on from now. The next [`RecipeEdits::take`] gives the recipes again.
    fn reload(&self, content: Arc<dyn std::any::Any + Send + Sync>);

    /// The recipes as they are now, if an edit changed them since the last call.
    fn take(&self) -> Option<super::Recipes>;
}
