//! The recipes of the vanilla data, as matching needs them.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{Book, Cut, ItemStack, ItemTable, Made, SpecialRecipe};

/// The items that one place of a recipe takes, by registry ID.
pub type Ingredient = BTreeSet<i32>;

/// A recipe whose items stand in a pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shaped {
    /// The width of the pattern, 1 to 3.
    pub width: usize,
    /// Row by row; `None` is an empty place.
    pub pattern: Vec<Option<Ingredient>>,
    /// The item and the count made.
    pub result: (i32, u8),
}

/// A recipe whose items stand anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shapeless {
    /// One for each item.
    pub ingredients: Vec<Ingredient>,
    /// The item and the count made.
    pub result: (i32, u8),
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
    /// The item made, one at a time.
    pub result: i32,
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
    /// The cooking recipes by furnace and input.
    pub cooking: BTreeMap<(CookingKind, i32), Cooking>,
    /// The experience that one use of a cooking recipe is worth, by its name.
    pub experience: BTreeMap<Arc<str>, f32>,
    /// The stonecutter's recipes, in the order that clients number them.
    pub cutting: Arc<[Cut]>,
    /// The recipes that the recipe book shows.
    pub book: Book,
    /// The recipes that read components.
    pub special: Vec<Arc<dyn SpecialRecipe>>,
}

impl Recipes {
    /// What the crafting grid makes of the stacks, row by row and `width` wide: a plain
    /// recipe, else the first special one.
    #[must_use]
    pub fn make(
        &self,
        grid: &[Option<&ItemStack>],
        width: usize,
        items: &ItemTable,
    ) -> Option<Made> {
        let ids: Vec<Option<i32>> = grid.iter().map(|s| s.map(|s| s.kind.id)).collect();
        match self.craft(&ids, width) {
            Some((id, count)) => ItemStack::new(items.by_id(id)?, count).map(Made::from),
            None => self.special.iter().find_map(|r| r.craft(grid, width)),
        }
    }

    /// The stonecutter's recipes for an item, in the order that its screen numbers them.
    pub fn cuts(&self, item: i32) -> impl Iterator<Item = &Cut> {
        self.cutting.iter().filter(move |c| c.input.contains(&item))
    }

    /// What the crafting grid makes. `grid` holds item IDs row by row, `width` wide.
    #[must_use]
    pub fn craft(&self, grid: &[Option<i32>], width: usize) -> Option<(i32, u8)> {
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
        let shaped = self.shaped.iter().find(|r| fits(r, false) || fits(r, true));
        if let Some(r) = shaped {
            return Some(r.result);
        }
        let items: Vec<i32> = cut.iter().filter_map(|i| *i).collect();
        self.shapeless
            .iter()
            .find(|r| covers(&r.ingredients, &items))
            .map(|r| r.result)
    }
}

/// Whether each item takes one ingredient and none is left.
pub(super) fn covers(ingredients: &[Ingredient], items: &[i32]) -> bool {
    fn assign(ingredients: &[Ingredient], items: &[i32], taken: &mut [bool]) -> bool {
        let Some((item, rest)) = items.split_first() else {
            return true;
        };
        for (i, ingredient) in ingredients.iter().enumerate() {
            if taken.get(i) == Some(&false) && ingredient.contains(item) {
                if let Some(t) = taken.get_mut(i) {
                    *t = true;
                }
                if assign(ingredients, rest, taken) {
                    return true;
                }
                if let Some(t) = taken.get_mut(i) {
                    *t = false;
                }
            }
        }
        false
    }
    ingredients.len() == items.len()
        && assign(ingredients, items, &mut vec![false; ingredients.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(id: i32) -> Ingredient {
        [id].into()
    }

    #[test]
    fn shaped_recipes_match_anywhere_and_mirrored() {
        // An axe: two of 1 over a stick 2.
        let recipes = Recipes {
            shaped: vec![Shaped {
                width: 2,
                pattern: vec![Some(one(1)), Some(one(1)), Some(one(2)), None],
                result: (9, 1),
            }],
            ..Recipes::default()
        };
        let grid = |cells: [i32; 9]| cells.map(|c| (c != 0).then_some(c));
        for cells in [[1, 1, 0, 2, 0, 0, 0, 0, 0], [0, 0, 0, 0, 1, 1, 0, 0, 2]] {
            assert_eq!(recipes.craft(&grid(cells), 3), Some((9, 1)), "{cells:?}");
        }
        assert_eq!(recipes.craft(&grid([1, 1, 0, 0, 0, 2, 0, 0, 0]), 3), None);
        assert_eq!(recipes.craft(&grid([1, 1, 1, 2, 0, 0, 0, 0, 0]), 3), None);
    }

    #[test]
    fn shapeless_recipes_need_each_ingredient_once() {
        let recipes = Recipes {
            shapeless: vec![Shapeless {
                ingredients: vec![[1, 2].into(), one(1)],
                result: (5, 4),
            }],
            ..Recipes::default()
        };
        assert_eq!(
            recipes.craft(&[Some(1), None, None, Some(2)], 2),
            Some((5, 4))
        );
        assert_eq!(recipes.craft(&[Some(2), Some(2)], 2), None);
        assert_eq!(recipes.craft(&[Some(1)], 2), None);
    }
}
