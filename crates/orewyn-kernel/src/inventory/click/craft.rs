//! The output of a crafting grid and what taking it costs.

use orewyn_model::item::ItemStack;

use super::moves::fill;
use super::{Board, Grid};

impl Board<'_> {
    /// Puts into the output slot what the grid makes now.
    pub(crate) fn refresh(&mut self) {
        let Some(Grid {
            result,
            first,
            width,
        }) = self.grid
        else {
            return;
        };
        let ids: Vec<Option<i32>> = self
            .slots
            .iter()
            .skip(first)
            .take(width * width)
            .map(|s| s.stack.as_ref().map(|s| s.kind.id))
            .collect();
        let made = self
            .recipes
            .craft(&ids, width)
            .and_then(|(id, count)| ItemStack::new(self.items.by_id(id)?, count));
        if let Some(slot) = self.slots.get_mut(result) {
            slot.stack = made;
        }
    }

    /// Takes one item of each place of the grid, and leaves what stays behind, such as a
    /// bucket.
    pub(super) fn consume(&mut self) {
        let Some(Grid { first, width, .. }) = self.grid else {
            return;
        };
        for slot in self.slots.iter_mut().skip(first).take(width * width) {
            let Some(stack) = slot.stack.take() else {
                continue;
            };
            slot.stack = stack.with_count(stack.count - 1);
            let left = stack
                .kind
                .remainder
                .as_deref()
                .and_then(|r| self.items.get(r))
                .and_then(|k| ItemStack::new(k, 1));
            if let Some(left) = left {
                if slot.stack.is_none() {
                    slot.stack = Some(left);
                } else {
                    self.spill.push(left);
                }
            }
        }
    }

    /// A click on the output: the cursor takes all of it, or nothing.
    pub(super) fn take_result(&mut self) {
        let Some(made) = self.result() else { return };
        let have = match &self.cursor {
            Some(held) if !held.same_as(&made) => return,
            Some(held) => held.count,
            None => 0,
        };
        if made.kind.max_stack.saturating_sub(have) >= made.count {
            self.consume();
            self.cursor = made.with_count(have + made.count);
        }
    }

    fn result(&self) -> Option<ItemStack> {
        let at = self.grid.as_ref()?.result;
        self.slots.get(at)?.stack.clone()
    }

    /// A shift click on the output: crafts as long as the grid makes the same item and all of
    /// it fits the inventory.
    pub(super) fn craft_all(&mut self) {
        let Some(first) = self.result() else { return };
        let Some(at) = self.grid.as_ref().map(|g| g.result) else {
            return;
        };
        // A grid holds at most 99 of each item.
        for _ in 0..99 {
            let Some(made) = self.result().filter(|m| m.same_as(&first)) else {
                return;
            };
            let order = (self.targets)(at, &made);
            let mut slots = self.slots.clone();
            let mut left = Some(made);
            fill(&mut slots, &order, &mut left);
            if left.is_some() {
                return;
            }
            self.slots = slots;
            self.consume();
            self.refresh();
        }
    }
}
