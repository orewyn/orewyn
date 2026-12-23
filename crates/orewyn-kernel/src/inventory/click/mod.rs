//! The click rules of every inventory screen, on a list of slots
//! ([ADR 0246](../../../../../docs/adr/0246-the-instance-owns-every-inventory.md)).
//!
//! A screen is a list of slots with rules, the cursor and, for crafting, a grid. Nothing here
//! makes an item: every click moves stacks, except a craft, which the recipe book pays for,
//! and the middle button in creative mode.

use orewyn_model::item::{ClickMode, Equip, ItemStack, Recipes, SlotClick};

mod buttons;
mod craft;
mod drag;
pub(crate) mod moves;
#[cfg(test)]
mod tests;

pub(crate) use drag::Drag;

/// The slot number of a click outside the screen.
const OUTSIDE: i16 = -999;

/// What a slot takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rule {
    Any,
    /// Only takes: the output of a furnace.
    Output,
    /// The output of the crafting grid.
    Result,
    /// An armour slot.
    Wear(Equip),
    /// The fuel of a furnace.
    Fuel,
    /// A shulker box takes no shulker box.
    NoShulker,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slot {
    pub stack: Option<ItemStack>,
    pub rule: Rule,
}

impl Slot {
    /// The most of `stack` that the slot takes; 0 for none.
    pub(crate) fn limit(&self, stack: &ItemStack) -> u8 {
        let max = stack.kind.max_stack;
        match self.rule {
            Rule::Any => max,
            Rule::Output | Rule::Result => 0,
            Rule::Wear(at) => u8::from(stack.kind.equip == Some(at)),
            Rule::Fuel => {
                if stack.kind.fuel > 0 {
                    max
                } else {
                    0
                }
            }
            Rule::NoShulker => {
                if stack.kind.name.ends_with("shulker_box") {
                    0
                } else {
                    max
                }
            }
        }
    }
}

/// A crafting grid on the screen.
#[derive(Debug, Clone)]
pub(crate) struct Grid {
    /// The slot of the output.
    pub result: usize,
    /// The first slot of the grid; the others follow, row by row.
    pub first: usize,
    /// 2 or 3.
    pub width: usize,
}

/// One screen while a click is worked out.
pub(crate) struct Board<'a> {
    pub slots: Vec<Slot>,
    pub cursor: Option<ItemStack>,
    /// The slots of the hotbar, for the number keys.
    pub hotbar: [usize; 9],
    pub off_hand: usize,
    pub grid: Option<Grid>,
    /// Where a shift click moves a stack from each slot, in order of preference.
    pub targets: &'a dyn Fn(usize, &ItemStack) -> Vec<usize>,
    pub creative: bool,
    pub recipes: &'a Recipes,
    pub items: &'a orewyn_model::item::ItemTable,
    /// What a craft left that has no slot; the caller puts it in the inventory.
    pub spill: Vec<ItemStack>,
}

/// Takes up to `count` from a slot.
pub(crate) fn split(from: &mut Option<ItemStack>, count: u8) -> Option<ItemStack> {
    let stack = from.take()?;
    let count = count.min(stack.count);
    *from = stack.with_count(stack.count - count);
    stack.with_count(count)
}

impl Board<'_> {
    /// Moves up to `count` of `from` into slot `to`. Returns how many went.
    pub(crate) fn put(&mut self, from: &mut Option<ItemStack>, to: usize, count: u8) -> u8 {
        let (Some(stack), Some(slot)) = (from.as_ref(), self.slots.get_mut(to)) else {
            return 0;
        };
        let have = match &slot.stack {
            Some(there) if !there.same_as(stack) => return 0,
            Some(there) => there.count,
            None => 0,
        };
        let moved = slot
            .limit(stack)
            .saturating_sub(have)
            .min(count)
            .min(stack.count);
        if moved > 0 {
            slot.stack = stack.with_count(have + moved);
            *from = stack.with_count(stack.count - moved);
        }
        moved
    }

    /// Carries out a click. A drag keeps its state in `drag`.
    pub(crate) fn click(&mut self, click: SlotClick, drag: &mut Drag) {
        self.refresh();
        let at = usize::try_from(click.slot)
            .ok()
            .filter(|i| *i < self.slots.len());
        if click.mode != ClickMode::QuickCraft {
            drag.clear();
        }
        match click.mode {
            ClickMode::Pickup if click.slot == OUTSIDE => self.drop_cursor(click.button),
            ClickMode::Pickup => {
                if let Some(at) = at {
                    self.pickup(at, click.button);
                }
            }
            ClickMode::QuickMove => {
                if let Some(at) = at {
                    self.quick_move(at);
                }
            }
            ClickMode::Swap => {
                if let Some(at) = at {
                    self.swap(at, click.button);
                }
            }
            ClickMode::Clone => {
                if let Some(at) = at {
                    self.clone_stack(at);
                }
            }
            // ponytail: there are no item entities, so nothing is thrown and the item stays.
            // Upgrade path: items on the ground of 0.3.0.
            ClickMode::Throw => {}
            ClickMode::QuickCraft => self.drag(click, drag),
            ClickMode::PickupAll => {
                if let Some(at) = at {
                    self.gather(at);
                }
            }
        }
        self.refresh();
    }
}
