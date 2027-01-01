//! The output of a crafting grid and what taking it costs.

use crate::kernel::claims::Charted;
use crate::model::item::{ItemStack, Made, MapChange};

use super::moves::fill;
use super::{Board, Grid, Make};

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

    fn made_by(&mut self, grid: &Grid) -> Option<Made> {
        if grid.make == Make::Anvil {
            return self.forge(grid).map(Made::from);
        }
        if grid.make == Make::Trade {
            return self.offered(grid.first).map(Made::from);
        }
        let inputs: Vec<Option<&ItemStack>> = self
            .slots
            .iter()
            .skip(grid.first)
            .take(grid.make.inputs())
            .map(|s| s.stack.as_ref())
            .collect();
        match grid.make {
            Make::Craft(width) => {
                let items: Vec<i32> = inputs.iter().flatten().map(|s| s.kind.id).collect();
                let locked = |made: &Made| {
                    let book = &self.recipes.book;
                    let known = self.unlocked.as_ref();
                    known.is_some_and(|k| book.locks(&items, made.stack.kind.id, k))
                };
                // A plugin answers only where no recipe takes the items, and the recipe book
                // locks nothing of that.
                match self.recipes.make(&inputs, width) {
                    Some(made) => Some(made).filter(|m| !locked(m)),
                    None => self.claimed.crafted.as_ref()?.made(&inputs),
                }
            }
            Make::Cut(choice) => {
                let input = inputs.first().copied().flatten()?;
                let cut = self.recipes.cuts(input.kind.id).nth(choice?.into())?;
                Some(cut.result.clone().into())
            }
            Make::Smith => match &self.claimed.smithed {
                Some(smithed) => smithed.made(&inputs),
                None => self.recipes.smith(&inputs),
            },
            Make::Grind => self.claimed.ground.as_ref()?.made(&inputs),
            // The pattern item stays.
            Make::Weave => {
                let woven = self.claimed.woven.as_ref()?.made(&inputs)?;
                Some(Made {
                    keep: vec![2],
                    ..woven
                })
            }
            Make::Anvil | Make::Trade => None,
            Make::Chart => self.claimed.charting.as_ref()?.made(&inputs, self.maps?),
        }
    }

    /// What the cartography table changes of its map.
    pub(super) fn chart(&self) -> Option<MapChange> {
        self.grid.as_ref().filter(|g| g.make == Make::Chart)?;
        match self.claimed.charting.as_ref()?.answer? {
            Charted::Change(change) => Some(change),
            Charted::Copy => None,
        }
    }

    /// The output as a player gets it: a scaled or locked map gets its new ID here, which
    /// the caller saves if the click counts. Call it before [`Self::consume`].
    pub(super) fn hand_out(&mut self, made: ItemStack) -> Option<ItemStack> {
        if self.chart().is_none() {
            return Some(made);
        }
        let (stack, new) = self.maps?.take(&made, self.charted.len())?;
        self.charted.push(new);
        Some(stack)
    }

    /// Takes one item of each place of the grid that the recipe does not keep, and leaves
    /// what stays behind, such as a bucket.
    pub(super) fn consume(&mut self) {
        let Some(Grid { first, make, .. }) = self.grid else {
            return;
        };
        if make == Make::Anvil {
            self.made = None;
            return self.consume_anvil(first);
        }
        if make == Make::Trade {
            return self.consume_trade(first);
        }
        let made = self.made.take();
        let count = made.as_ref().map_or(0, |m| u32::from(m.stack.count));
        self.crafted = self.crafted.saturating_add(count);
        self.taken = self
            .taken
            .take()
            .or_else(|| made.as_ref().map(|m| m.stack.clone()));
        let (keep, given) = made.map(|m| (m.keep, m.left)).unwrap_or_default();
        let inputs = self.slots.iter_mut().skip(first).take(make.inputs());
        for (i, slot) in inputs.enumerate() {
            let Some(stack) = slot.stack.take() else {
                continue;
            };
            // A grindstone uses up both inputs and leaves nothing behind.
            if make == Make::Grind {
                continue;
            }
            if keep.contains(&i) {
                slot.stack = Some(stack);
                continue;
            }
            slot.stack = stack.with_count(stack.count - 1);
            let left = match &given {
                Some(given) => given.iter().find(|g| g.0 == i).map(|g| g.1.clone()),
                None => stack
                    .kind
                    .remainder
                    .as_deref()
                    .and_then(|r| self.items.get(r))
                    .and_then(|k| ItemStack::new(k, 1)),
            };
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
        if made.kind.max_stack.saturating_sub(have) >= made.count
            && let Some(made) = self.hand_out(made)
        {
            self.consume();
            self.cursor = made.with_count(have + made.count);
        }
    }

    pub(super) fn result(&self) -> Option<ItemStack> {
        let at = self.grid.as_ref()?.result;
        self.slots
            .get(at)?
            .stack
            .clone()
            .filter(|_| self.may_take())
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
            let new_maps = self.charted.len();
            let mut slots = self.slots.clone();
            let mut left = self.hand_out(made);
            if left.is_none() {
                return;
            }
            fill(&mut slots, &order, &mut left, self.recipes);
            if left.is_some() {
                self.charted.truncate(new_maps);
                return;
            }
            self.slots = slots;
            self.consume();
            self.refresh();
        }
    }
}
