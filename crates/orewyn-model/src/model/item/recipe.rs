//! The recipes of the vanilla data, as matching needs them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{Book, Brewing, ContainerFormat, Cut, ItemStack, Made, SpecialRecipe};

/// The items that one place of a recipe takes, by registry ID.
pub type Ingredient = BTreeSet<i32>;

/// A recipe whose items stand in a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shaped {
    /// The width of the pattern, 1 to 3.
    pub width: usize,
    /// Row by row; `None` is an empty place.
    pub pattern: Vec<Option<Ingredient>>,
    /// What is made.
    pub result: ItemStack,
}

/// A recipe whose items stand anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shapeless {
    /// One for each item.
    pub ingredients: Vec<Ingredient>,
    /// What is made.
    pub result: ItemStack,
}

/// The crafting recipes of one source.
#[derive(Debug, Clone, Default)]
pub struct Grids {
    /// The shaped recipes, in the order of their names.
    pub shaped: Vec<Shaped>,
    /// The shapeless recipes, in the order of their names.
    pub shapeless: Vec<Shapeless>,
}

/// One recipe of the smithing table: a template, a base and an addition.
#[derive(Debug, Clone)]
pub struct Smithing {
    /// Its ID, which advancements name.
    pub name: Arc<str>,
    /// What each of the three places takes, in that order.
    pub inputs: [Ingredient; 3],
    /// What the three stacks make, which reads components and so is storage's.
    pub recipe: Arc<dyn SpecialRecipe>,
}

/// The kinds of furnace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CookingKind {
    /// A furnace.
    Smelting,
    /// A blast furnace.
    Blasting,
    /// A smoker.
    Smoking,
    /// A campfire or soul campfire.
    Campfire,
}

/// What a furnace makes of one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cooking {
    /// The name of the recipe, which a furnace counts for the experience it owes.
    pub recipe: Arc<str>,
    /// What is made, at each time.
    pub result: ItemStack,
    /// How long it cooks, in ticks.
    pub time: u16,
}

/// Every recipe that the instance can do.
#[derive(Debug, Clone, Default)]
pub struct Recipes {
    /// The shaped recipes, in the order of their names.
    pub shaped: Vec<Shaped>,
    /// The shapeless recipes, in the order of their names.
    pub shapeless: Vec<Shapeless>,
    /// What plugins added to the two above, tried first.
    pub added: Grids,
    /// The smithing table's recipes, those of plugins first.
    pub smithing: Vec<Smithing>,
    /// The cooking recipes by furnace and input.
    pub cooking: BTreeMap<(CookingKind, i32), Cooking>,
    /// The experience that one use of a cooking recipe is worth, by its name.
    pub experience: BTreeMap<Arc<str>, f32>,
    /// The stonecutter's recipes, in the order that clients number them.
    pub cutting: Arc<[Cut]>,
    /// The recipes of the brewing stand.
    pub brewing: Brewing,
    /// The recipes that the recipe book shows.
    pub book: Book,
    /// The recipes that read components.
    pub special: Vec<Arc<dyn SpecialRecipe>>,
    /// The grindstone; `None` where no storage reads components.
    pub grinding: Option<Arc<dyn super::Grinding>>,
    /// The loom; `None` where no storage reads components.
    pub weaving: Option<Arc<dyn super::Weaving>>,
    /// What reads the components of an input; `None` where no storage does.
    pub format: Option<Arc<dyn ContainerFormat>>,
}

impl Recipes {
    /// Whether the stack carries a map, which is what a cartography table takes.
    #[must_use]
    pub fn mapped(&self, stack: &ItemStack) -> bool {
        let format = self.format.as_deref();
        format.is_some_and(|f| f.mapped(&stack.components))
    }

    /// What the crafting grid makes of the stacks, row by row and `width` wide: a plain
    /// recipe, else the first special one.
    #[must_use]
    pub fn make(&self, grid: &[Option<&ItemStack>], width: usize) -> Option<Made> {
        let ids: Vec<Option<i32>> = grid.iter().map(|s| s.map(|s| s.kind.id)).collect();
        match self.craft(&ids, width) {
            Some(made) => Some(made.clone().into()),
            None => self.special.iter().find_map(|r| r.craft(grid, width)),
        }
    }

    /// What the smithing table makes of its template, base and addition.
    #[must_use]
    pub fn smith(&self, grid: &[Option<&ItemStack>]) -> Option<Made> {
        self.smithing.iter().find_map(|s| s.recipe.craft(grid, 3))
    }

    /// The ID of the recipe by which the smithing table makes something of these.
    #[must_use]
    pub fn smithed_by(&self, grid: &[Option<&ItemStack>]) -> Option<Arc<str>> {
        let made = |s: &&Smithing| s.recipe.craft(grid, 3).is_some();
        self.smithing.iter().find(made).map(|s| Arc::clone(&s.name))
    }

    /// The items that each place of the smithing table takes, over every recipe.
    #[must_use]
    pub fn smithing_sets(&self) -> [Ingredient; 3] {
        std::array::from_fn(|at| {
            let inputs = self.smithing.iter().filter_map(|s| s.inputs.get(at));
            inputs.flatten().copied().collect()
        })
    }

    /// Whether a recipe of the smithing table takes `item` in the place `at`, 0 to 2.
    #[must_use]
    pub fn smiths(&self, at: usize, item: i32) -> bool {
        let takes = |s: &Smithing| s.inputs.get(at).is_some_and(|i| i.contains(&item));
        self.smithing.iter().any(takes)
    }

    /// The stonecutter's recipes for an item, in the order that its screen numbers them.
    pub fn cuts(&self, item: i32) -> impl Iterator<Item = &Cut> {
        self.cutting.iter().filter(move |c| c.input.contains(&item))
    }

    /// What the crafting grid makes. `grid` holds item IDs row by row, `width` wide.
    #[must_use]
    pub fn craft(&self, grid: &[Option<i32>], width: usize) -> Option<&ItemStack> {
        let used: Vec<(usize, usize)> = (0..grid.len())
            .filter(|i| grid.get(*i).is_some_and(Option::is_some))
            .map(|i| (i % width, i / width))
            .collect();
        let left = used.iter().map(|(x, _)| *x).min()?;
        let top = used.iter().map(|(_, y)| *y).min()?;
        let w = used.iter().map(|(x, _)| *x).max()? - left + 1;
        let h = used.iter().map(|(_, y)| *y).max()? - top + 1;
        let at = |x: usize, y: usize| grid.get((top + y) * width + left + x).copied().flatten();
        let cut: Vec<Option<i32>> = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| at(x, y))
            .collect();
        find(&self.added.shaped, &self.added.shapeless, &cut, w)
            .or_else(|| find(&self.shaped, &self.shapeless, &cut, w))
    }
}

/// The result of the first recipe that the grid `cut` to its items, `w` wide, is.
fn find<'a>(
    shaped: &'a [Shaped],
    shapeless: &'a [Shapeless],
    cut: &[Option<i32>],
    w: usize,
) -> Option<&'a ItemStack> {
    let fits = |r: &Shaped, mirrored: bool| {
        r.width == w
            && r.pattern.len() == cut.len()
            && cut.iter().enumerate().all(|(i, have)| {
                let x = if mirrored { w - 1 - i % w } else { i % w };
                match (r.pattern.get(i / w * w + x), have) {
                    (Some(Some(want)), Some(item)) => want.contains(item),
                    (Some(None), None) => true,
                    _ => false,
                }
            })
    };
    if let Some(r) = shaped.iter().find(|r| fits(r, false) || fits(r, true)) {
        return Some(&r.result);
    }
    let items: Vec<i32> = cut.iter().filter_map(|i| *i).collect();
    shapeless
        .iter()
        .find(|r| covers(&r.ingredients, &items))
        .map(|r| &r.result)
}
/// Whether each item takes one ingredient and none is left: a matching of items to
/// ingredients, in polynomial time, as a plugin's ingredients are untrusted.
pub(super) fn covers(ingredients: &[Ingredient], items: &[i32]) -> bool {
    /// Gives `item` an ingredient, moving others that can take another one.
    fn place(
        ingredients: &[Ingredient],
        items: &[i32],
        item: usize,
        owner: &mut [Option<usize>],
        seen: &mut [bool],
    ) -> bool {
        let Some(id) = items.get(item) else {
            return false;
        };
        for (i, ingredient) in ingredients.iter().enumerate() {
            if !ingredient.contains(id) || seen.get(i) != Some(&false) {
                continue;
            }
            if let Some(s) = seen.get_mut(i) {
                *s = true;
            }
            let free = match owner.get(i).copied().flatten() {
                None => true,
                Some(other) => place(ingredients, items, other, owner, seen),
            };
            if free {
                if let Some(o) = owner.get_mut(i) {
                    *o = Some(item);
                }
                return true;
            }
        }
        false
    }
    let n = ingredients.len();
    let mut owner = vec![None; n];
    n == items.len()
        && (0..n).all(|item| place(ingredients, items, item, &mut owner, &mut vec![false; n]))
}

#[cfg(test)]
mod tests;
