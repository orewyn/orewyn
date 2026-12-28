//! Where the places of a recipe stand in a grid, and which items go there.

use crate::model::item::{BookRecipe, Ingredient, ItemStack};

/// A place of the grid, row by row from 0, and the items that it takes.
pub(super) type Cell<'a> = (usize, &'a Ingredient);

/// The places that a recipe fills in a grid `width` wide, as vanilla places them: a pattern
/// that is narrower or lower than half the grid stands in the middle. `None` if it does not fit.
pub(super) fn spots(recipe: &BookRecipe, width: usize) -> Option<Vec<Cell<'_>>> {
    let (w, h) = recipe
        .shape
        .map_or((width, width), |(w, h)| (w.into(), h.into()));
    let fits = w <= width && h <= width && recipe.ingredients.len() <= width * width;
    // Twice the size below the grid's is what vanilla's `size < width / 2` means.
    let offset = |size: usize| {
        if size * 2 < width {
            (width - size) / 2
        } else {
            0
        }
    };
    let (left, top) = (offset(w), offset(h));
    fits.then(|| {
        let cells = recipe.ingredients.iter().enumerate();
        cells
            .filter_map(|(i, cell)| {
                let (x, y) = (i % w.max(1), i / w.max(1));
                Some(((top + y) * width + left + x, cell.as_ref()?))
            })
            .collect()
    })
}

/// Which sort of stack fills each cell with `amount` items, or `None` if they do not suffice.
/// A matching of cells to sorts, each sort taking as many cells as it has `amount`s: it stays
/// quick whatever a client asks for.
pub(super) fn assign(
    cells: &[Cell<'_>],
    sorts: &[(ItemStack, u32)],
    amount: u8,
) -> Option<Vec<usize>> {
    let room: Vec<u32> = sorts
        .iter()
        .map(|(stack, count)| {
            let fits = stack.kind.max_stack >= amount;
            u32::from(fits) * (count / u32::from(amount))
        })
        .collect();
    let mut taken = vec![None; cells.len()];
    for cell in 0..cells.len() {
        let mut seen = vec![false; sorts.len()];
        if !augment(cell, cells, sorts, &room, &mut taken, &mut seen) {
            return None;
        }
    }
    taken.into_iter().collect()
}

fn augment(
    cell: usize,
    cells: &[Cell<'_>],
    sorts: &[(ItemStack, u32)],
    room: &[u32],
    taken: &mut [Option<usize>],
    seen: &mut [bool],
) -> bool {
    for (sort, (stack, _)) in sorts.iter().enumerate() {
        let wanted = cells
            .get(cell)
            .is_some_and(|c| c.1.contains(&stack.kind.id));
        if !wanted || seen.get(sort) != Some(&false) {
            continue;
        }
        if let Some(s) = seen.get_mut(sort) {
            *s = true;
        }
        let users: Vec<usize> = (0..taken.len())
            .filter(|&c| taken.get(c) == Some(&Some(sort)))
            .collect();
        let free = room.get(sort).is_some_and(|&r| users.len() < r as usize);
        // Else one of the cells that use this sort moves to another.
        if free
            || users
                .into_iter()
                .any(|other| augment(other, cells, sorts, room, taken, seen))
        {
            if let Some(t) = taken.get_mut(cell) {
                *t = Some(sort);
            }
            return true;
        }
    }
    false
}
