//! The click rules of every inventory screen, on a list of slots
//! ([ADR 0246](../../../../../docs/adr/0246-the-instance-owns-every-inventory.md)).
//!
//! A screen is a list of slots with rules, the cursor and, for crafting, a grid. Nothing here
//! makes an item: every click moves stacks, except a craft, which the recipe book pays for,
//! and the middle button in creative mode.

use crate::model::item::{ClickMode, Equip, ItemStack, Made, Maps, NewMap, Recipes, SlotClick};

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
    /// One of any item: what an enchanting table enchants.
    Single,
    /// A shulker box takes no shulker box.
    NoShulker,
    /// Only the items with these names, without `minecraft:`.
    Only(&'static [&'static str]),
}

/// The items that the first slot of a cartography table takes: vanilla's `#clonable_maps`, the
/// items that carry a map. The kernel reads no component, so it cannot ask for `map_id`.
pub(crate) const CHART_MAPS: [&str; 17] = [
    "filled_map",
    "ocean_monument_map",
    "woodland_mansion_map",
    "buried_trial_chambers_map",
    "jungle_pyramid_map",
    "swamp_hut_map",
    "desert_village_map",
    "plains_village_map",
    "savanna_village_map",
    "snowy_village_map",
    "taiga_village_map",
    "buried_treasure_map",
    "buried_ancient_city_map",
    "buried_mineshaft_map",
    "desert_pyramid_map",
    "abandoned_camp_map",
    "warm_ocean_ruins_map",
];

/// Whether the item is one of `names`, without `minecraft:`.
pub(crate) fn is_one_of(stack: &ItemStack, names: &[&str]) -> bool {
    let name = stack.kind.name.strip_prefix("minecraft:");
    name.is_some_and(|n| names.contains(&n))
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
            Rule::Single => 1,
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
            Rule::Only(names) => {
                if is_one_of(stack, names) {
                    max
                } else {
                    0
                }
            }
        }
    }
}

/// How a grid makes its output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Make {
    /// A crafting grid this wide, 2 or 3.
    Craft(usize),
    /// A stonecutter, with the chosen recipe.
    Cut(Option<u16>),
    /// A cartography table.
    Chart,
}

impl Make {
    /// How many slots it takes from.
    pub(crate) const fn inputs(self) -> usize {
        match self {
            Self::Craft(width) => width * width,
            Self::Cut(_) => 1,
            Self::Chart => 2,
        }
    }
}

/// A crafting grid or a station on the screen.
#[derive(Debug, Clone)]
pub(crate) struct Grid {
    /// The slot of the output.
    pub result: usize,
    /// The first slot that it takes from; the others follow, row by row.
    pub first: usize,
    pub make: Make,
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
    pub items: &'a crate::model::item::ItemTable,
    /// The maps of the save; `None` where none are kept.
    pub maps: Option<&'a dyn Maps>,
    /// The new maps of what the click took.
    pub charted: Vec<NewMap>,
    /// What a craft left that has no slot; the caller puts it in the inventory.
    pub spill: Vec<ItemStack>,
    /// What the click threw out of the screen, into the world.
    pub thrown: Vec<ItemStack>,
    /// What the grid makes now.
    pub made: Option<Made>,
    /// What the click took from the output.
    pub taken: Option<ItemStack>,
    /// How many items the click took out of an output, over every craft.
    pub crafted: u32,
    /// The slots that the click's drag filled.
    pub dragged: Vec<usize>,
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
            ClickMode::Throw => {
                if let Some(at) = at {
                    self.throw(at, click.button);
                }
            }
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
