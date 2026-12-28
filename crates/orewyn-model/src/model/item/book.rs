//! The recipe book: the recipes that it can show, and what one player's book holds
//! ([ADR-0287](../../../../../docs/adr/ADR-0287-the-recipe-book.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::model::full_id;

use super::Ingredient;
use super::recipe::covers;

/// The four books that a client keeps settings for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BookKind {
    /// The crafting table and the player's own grid.
    Crafting,
    /// The furnace.
    Furnace,
    /// The blast furnace.
    BlastFurnace,
    /// The smoker.
    Smoker,
}

impl BookKind {
    /// Every book, in the order of the protocol.
    pub const ALL: [Self; 4] = [
        Self::Crafting,
        Self::Furnace,
        Self::BlastFurnace,
        Self::Smoker,
    ];
}

/// The tab of a book that a recipe is listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are vanilla's categories")]
pub enum BookCategory {
    CraftingBuildingBlocks,
    CraftingRedstone,
    CraftingEquipment,
    CraftingMisc,
    FurnaceFood,
    FurnaceBlocks,
    FurnaceMisc,
    BlastFurnaceBlocks,
    BlastFurnaceMisc,
    SmokerFood,
}

/// How the slots of a recipe show, beyond the items that they take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    /// The items as they are.
    Plain,
    /// A dye on a target; the result shows in the dye's colour.
    Dyed,
    /// A potion, which gives the result its effect.
    Potion {
        /// The place of the recipe that takes the potion.
        source: usize,
    },
}

/// The times of a cooking recipe.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Heat {
    /// Ticks to cook one item.
    pub time: u16,
    /// Experience for one item.
    pub experience: f32,
}

/// A recipe as the book shows and places it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookRecipe {
    /// Its name, such as `minecraft:oak_door`.
    pub name: Arc<str>,
    /// The book that lists it.
    pub kind: BookKind,
    /// The tab.
    pub category: BookCategory,
    /// Recipes of one group share a button; numbered from 0.
    pub group: Option<u32>,
    /// Whether unlocking it shows a toast.
    pub notification: bool,
    /// Width and height of a shaped recipe.
    pub shape: Option<(u8, u8)>,
    /// The places, row by row for a shaped recipe, where `None` is empty.
    pub ingredients: Vec<Option<Ingredient>>,
    /// The item and the count made.
    pub result: (i32, u8),
    /// The item of the block that makes it.
    pub station: i32,
    /// How the client draws the slots.
    pub look: Look,
    /// The times of a cooking recipe.
    pub heat: Option<Heat>,
}

impl BookRecipe {
    /// Whether a grid that holds these items, and no others, is this recipe's.
    #[must_use]
    pub fn takes(&self, items: &[i32]) -> bool {
        let wanted: Vec<Ingredient> = self.ingredients.iter().flatten().cloned().collect();
        covers(&wanted, items)
    }
}

/// Every recipe that a book can hold. A recipe's place here is its ID on the client.
#[derive(Debug, Clone, Default)]
pub struct Book {
    recipes: Vec<Arc<BookRecipe>>,
    ids: BTreeMap<Arc<str>, u32>,
}

impl Book {
    /// A book of these recipes, numbered in their order.
    #[must_use]
    pub fn new(recipes: Vec<BookRecipe>) -> Self {
        let recipes: Vec<_> = recipes.into_iter().map(Arc::new).collect();
        let ids = (0..).zip(&recipes).map(|(i, r)| (Arc::clone(&r.name), i));
        Self {
            ids: ids.collect(),
            recipes,
        }
    }

    /// The recipe with this ID.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&Arc<BookRecipe>> {
        self.recipes.get(usize::try_from(id).ok()?)
    }

    /// The ID of the recipe with this name.
    #[must_use]
    pub fn id(&self, name: &str) -> Option<u32> {
        self.ids.get(name).copied()
    }

    /// Whether a crafting grid of these items that makes `result` is of a recipe that the
    /// book shows but `known` does not hold, as `limited_crafting` refuses. What no entry of
    /// the book makes cannot be unlocked, so it is never locked.
    #[must_use]
    pub fn locks(&self, items: &[i32], result: i32, known: &BTreeSet<String>) -> bool {
        let mut listed = false;
        let entries = self
            .recipes
            .iter()
            .filter(|r| r.kind == BookKind::Crafting && r.result.0 == result && r.takes(items));
        for recipe in entries {
            if known.contains(&*recipe.name) {
                return false;
            }
            listed = true;
        }
        listed
    }

    /// The names that `wanted` means to `recipe give` and to plugins: every recipe for `*`,
    /// else the one of this name, which may lack `minecraft:`. `None` for a recipe that the
    /// book does not show.
    #[must_use]
    pub fn named(&self, wanted: &str) -> Option<Vec<&str>> {
        if wanted == "*" {
            return Some(self.recipes.iter().map(|r| &*r.name).collect());
        }
        let found = self.id(&full_id(wanted)).and_then(|id| self.get(id))?;
        Some(vec![&*found.name])
    }

    /// Every recipe, in the order of the IDs.
    #[must_use]
    pub fn recipes(&self) -> &[Arc<BookRecipe>] {
        &self.recipes
    }
}

/// Whether a book is open and shows only what can be made now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookSettings {
    /// The book is open.
    pub open: bool,
    /// Only the craftable recipes show.
    pub filtering: bool,
}

/// What one player's recipe book holds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct RecipeBook {
    /// The names of the unlocked recipes. A name that the book cannot show is kept too.
    pub known: BTreeSet<String>,
    /// The unlocked recipes that the player has not looked at.
    pub highlight: BTreeSet<String>,
    /// The settings, in the order of [`BookKind::ALL`].
    pub settings: [BookSettings; 4],
}

/// A click on a recipe of the book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct PlaceRecipe {
    /// The window, 0 for the player's own inventory.
    pub window: i32,
    /// The recipe's ID in the book.
    pub recipe: u32,
    /// Whether as many as possible are asked for.
    pub max: bool,
    /// The first input slot of the window, which the instance adds.
    pub slot: i16,
    /// The block of the open container, which the instance adds.
    pub block: Option<[i32; 3]>,
}

/// What the client is told about its recipe book.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BookUpdate {
    /// Which books are open and filtering.
    Settings([BookSettings; 4]),
    /// Recipes join the book.
    Add {
        /// The ID, the recipe, whether to show a toast and whether to highlight it.
        entries: Vec<(u32, Arc<BookRecipe>, bool, bool)>,
        /// Whether they are the whole book.
        replace: bool,
    },
    /// Recipes leave the book.
    Remove(Vec<u32>),
    /// A recipe that cannot be placed shows as a ghost in the grid of the window.
    Ghost {
        /// The window.
        window: i32,
        /// The recipe.
        recipe: Arc<BookRecipe>,
    },
}
