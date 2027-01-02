//! What is told of the recipe of a result that a player takes.

use std::sync::Arc;

use crate::kernel::advancements::item;
use crate::kernel::statistics::facts::Fact;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Deed;
use crate::model::item::{BookKind, ItemStack};

impl State {
    /// Tells of the recipe that made `result` of the stacks of a crafting grid.
    pub(super) fn tell_recipe_used(
        &mut self,
        player: EntityId,
        result: i32,
        grid: &[Option<&ItemStack>],
        width: usize,
    ) {
        let data = Arc::clone(&self.inventories.data);
        let items: Vec<i32> = grid.iter().flatten().map(|s| s.kind.id).collect();
        // ponytail: several dyes on one item unlock nothing, as the book's entry takes one.
        // Upgrade path: matching that names its recipe.
        let made = data
            .recipes
            .book
            .recipes()
            .iter()
            .find(|r| r.kind == BookKind::Crafting && r.result.0 == result && r.takes(&items));
        if let Some(recipe) = made {
            self.tell_fact(player, Fact::UsedRecipe(&recipe.name));
        }
        // A special recipe, such as the decorated pot's, is not in the book.
        let name = made.map(|r| Arc::clone(&r.name));
        if let Some(name) = name.or_else(|| data.recipes.special_by(grid, width)) {
            self.tell_recipe_crafted(player, &name, grid);
        }
    }

    /// Tells the advancements of what the recipe `name` was made.
    pub(super) fn tell_recipe_crafted(
        &mut self,
        player: EntityId,
        name: &str,
        grid: &[Option<&ItemStack>],
    ) {
        self.deed(player, || Deed::Crafted {
            recipe: name.to_owned(),
            ingredients: grid.iter().flatten().map(|s| item(s)).collect(),
        });
    }
}
