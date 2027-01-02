//! Which items take which ingredients of a recipe with no pattern.

use super::Ingredient;

/// Whether each item takes one ingredient and none is left: a matching of items to
/// ingredients, in polynomial time, as a plugin's ingredients are untrusted.
pub(in crate::model::item) fn covers(ingredients: &[Ingredient], items: &[i32]) -> bool {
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
