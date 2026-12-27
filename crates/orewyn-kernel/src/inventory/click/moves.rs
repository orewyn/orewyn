//! Shift clicks, and putting a stack wherever it fits.

use crate::model::item::{ItemStack, Recipes};

use super::{Board, Rule, Slot};

/// Puts a stack into the slots of `order`: onto the same items first, then into empty ones.
/// What does not fit stays in `stack`.
pub(crate) fn fill(
    slots: &mut [Slot],
    order: &[usize],
    stack: &mut Option<ItemStack>,
    recipes: &Recipes,
) {
    for empty in [false, true] {
        for &i in order {
            let (Some(held), Some(slot)) = (stack.as_ref(), slots.get_mut(i)) else {
                continue;
            };
            let have = match &slot.stack {
                Some(there) if !empty && there.same_as(held) => there.count,
                None if empty => 0,
                _ => continue,
            };
            let moved = slot
                .limit(held, recipes)
                .saturating_sub(have)
                .min(held.count);
            if moved > 0 {
                slot.stack = held.with_count(have + moved);
                *stack = held.with_count(held.count - moved);
            }
        }
    }
}

impl Board<'_> {
    pub(super) fn quick_move(&mut self, at: usize) {
        if self.slots.get(at).is_some_and(|s| s.rule == Rule::Result) {
            return self.craft_all();
        }
        let Some(mut stack) = self.slots.get(at).and_then(|s| s.stack.clone()) else {
            return;
        };
        let order = (self.targets)(at, &stack);
        let mut left = Some(stack.clone());
        fill(&mut self.slots, &order, &mut left, self.recipes);
        stack.count = left.map_or(0, |l| l.count);
        let left = stack.with_count(stack.count);
        if let Some(slot) = self.slots.get_mut(at) {
            slot.stack = left;
        }
    }
}
