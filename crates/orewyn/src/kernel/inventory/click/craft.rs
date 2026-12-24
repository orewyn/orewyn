//! The output of a crafting grid and what taking it costs.

use crate::model::item::{ItemStack, Made};

use super::moves::fill;
use super::{Board, Grid, Make, is_one_of};

impl Board<'_> {
    /// Puts into the output slot what the grid makes now.
    pub(crate) fn refresh(&mut self) {
        let Some(grid) = self.grid.clone() else {
            return;
        };
        self.made = self.made_by(&grid);
        if let Some(slot) = self.slots.get_mut(grid.result) {
            slot.stack = self.made.as_ref().map(|m| m.stack.clone());
        }
    }

    fn made_by(&self, grid: &Grid) -> Option<Made> {
        let inputs: Vec<Option<&ItemStack>> = self
            .slots
            .iter()
            .skip(grid.first)
            .take(grid.make.inputs())
            .map(|s| s.stack.as_ref())
            .collect();
        match grid.make {
            Make::Craft(width) => self.recipes.make(&inputs, width, self.items),
            Make::Cut(choice) => {
                let input = inputs.first().copied().flatten()?;
                let cut = self.recipes.cuts(input.kind.id).nth(choice?.into())?;
                let (id, count) = cut.result;
                ItemStack::new(self.items.by_id(id)?, count).map(Made::from)
            }
            // ponytail: only the copy, which needs no map data. Scaling and locking change
            // a map's saved data, which orewyn does not have. Upgrade path: maps.
            Make::Chart => {
                let map = inputs.first().copied().flatten()?;
                let other = inputs.get(1).copied().flatten()?;
                (is_one_of(map, &["filled_map"]) && is_one_of(other, &["map"]))
                    .then(|| map.with_count(2))
                    .flatten()
                    .map(Made::from)
            }
        }
    }

    /// Takes one item of each place of the grid that the recipe does not keep, and leaves
    /// what stays behind, such as a bucket.
    pub(super) fn consume(&mut self) {
        let Some(Grid { first, make, .. }) = self.grid else {
            return;
        };
        let made = self.made.take();
        let count = made.as_ref().map_or(0, |m| u32::from(m.stack.count));
        self.crafted = self.crafted.saturating_add(count);
        self.taken = self
            .taken
            .take()
            .or_else(|| made.as_ref().map(|m| m.stack.clone()));
        let keep = made.map(|m| m.keep).unwrap_or_default();
        let inputs = self.slots.iter_mut().skip(first).take(make.inputs());
        for (i, slot) in inputs.enumerate() {
            let Some(stack) = slot.stack.take() else {
                continue;
            };
            if keep.contains(&i) {
                slot.stack = Some(stack);
                continue;
            }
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
