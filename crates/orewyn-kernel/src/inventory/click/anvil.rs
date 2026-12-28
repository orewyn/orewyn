//! Taking the result of an anvil, which costs levels and uses up what was put in.

use crate::model::item::{Forged, ItemStack};

use super::{Board, Grid};

/// The anvil of the screen while a click is worked out.
pub(crate) struct Anvil<'a> {
    /// What the two inputs make.
    pub forge: &'a dyn Fn(&ItemStack, Option<&ItemStack>) -> Forged,
    /// The level of the player.
    pub level: u32,
    /// What the inputs make now.
    pub forged: Forged,
    /// The levels that the player paid for what the click took.
    pub paid: u32,
    /// Whether the click took a result.
    pub used: bool,
}

impl<'a> Anvil<'a> {
    /// The levels paid, if the click took a result.
    pub(crate) fn payment(&self) -> Option<u32> {
        self.used.then_some(self.paid)
    }

    pub(crate) fn new(
        forge: &'a dyn Fn(&ItemStack, Option<&ItemStack>) -> Forged,
        level: u32,
    ) -> Self {
        Self {
            forge,
            level,
            forged: Forged::default(),
            paid: 0,
            used: false,
        }
    }
}

impl Board<'_> {
    /// Whether the player may take what the output shows: an anvil asks for the levels.
    pub(super) fn may_take(&self) -> bool {
        self.anvil
            .as_ref()
            .is_none_or(|a| self.creative || a.forged.cost > 0 && a.level >= a.forged.cost)
    }

    /// What the anvil makes of its two slots.
    pub(super) fn forge(&mut self, grid: &Grid) -> Option<ItemStack> {
        let stack = |i: usize| self.slots.get(i).and_then(|s| s.stack.as_ref());
        let anvil = self.anvil.as_mut()?;
        anvil.forged = stack(grid.first).map_or_else(Forged::default, |input| {
            (anvil.forge)(input, stack(grid.first + 1))
        });
        anvil.forged.result.clone()
    }

    /// Pays for the result and takes the inputs that it used.
    pub(super) fn consume_anvil(&mut self, first: usize) {
        let creative = self.creative;
        let Some(anvil) = self.anvil.as_mut() else {
            return;
        };
        let forged = std::mem::take(&mut anvil.forged);
        anvil.used = true;
        if !creative {
            anvil.level = anvil.level.saturating_sub(forged.cost);
            anvil.paid = anvil.paid.saturating_add(forged.cost);
        }
        self.taken = self.taken.take().or(forged.result);
        if let Some(slot) = self.slots.get_mut(first) {
            slot.stack = None;
        }
        if let Some(slot) = self.slots.get_mut(first + 1) {
            if forged.materials > 0 {
                slot.stack = slot
                    .stack
                    .take()
                    .and_then(|s| s.with_count(s.count.saturating_sub(forged.materials)));
            } else if !forged.only_rename {
                slot.stack = None;
            }
        }
    }
}
