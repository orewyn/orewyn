//! A composter as plugins read and write it: one slot, which takes an item to compost and
//! holds the bone meal of a ready composter.

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::Reaction;

use super::transfer::composter;
use crate::kernel::tick::State;
use crate::model::item::{ItemData, ItemStack, SlotStacks, SlotWrite};

/// The level of a composter that holds bone meal, and the first that takes nothing.
const READY: u8 = 8;
const FULL: u8 = 7;

/// What a write of the slot asks of a composter.
#[derive(Debug)]
pub(crate) enum Asked {
    Nothing,
    /// The bone meal comes out.
    Take,
    /// One item goes in to compost.
    Feed(ItemStack),
}

/// What the slot of a composter of `level` holds.
fn held(items: &ItemData, level: u8) -> Option<ItemStack> {
    let kind = (level == READY).then(|| items.table.get("minecraft:bone_meal"));
    ItemStack::new(kind.flatten()?, 1)
}

/// The number of slots of a composter of `level`, and what they hold.
pub(crate) fn slots(items: &ItemData, level: u8) -> (u8, SlotStacks) {
    let held = held(items, level).map(|stack| (0, Some(stack)));
    (1, held.into_iter().collect())
}

/// What setting the slot of a composter of `level` to `stack` asks. The plugin that claims a
/// composter decides what goes in, so a `claimed` one is asked about any single item.
///
/// # Errors
///
/// A stack that the composter does not take.
pub(crate) fn asked(
    items: &ItemData,
    level: u8,
    stack: Option<&ItemStack>,
    claimed: bool,
) -> Result<Asked, String> {
    let held = held(items, level);
    let refused = |why: &str| Err(why.to_owned());
    match stack {
        None if held.is_some() => Ok(Asked::Take),
        None => Ok(Asked::Nothing),
        Some(stack) if held.as_ref() == Some(stack) => Ok(Asked::Nothing),
        Some(_) if !claimed && level >= FULL => refused("the composter is full"),
        Some(stack) if stack.count != 1 => refused("a composter takes one item at a time"),
        Some(stack) if !claimed && stack.kind.compost == 0 => refused("the item does not compost"),
        Some(stack) => Ok(Asked::Feed(stack.clone())),
    }
}

/// The state of a composter with nothing in it.
pub(crate) fn emptied(registry: &BlockRegistry) -> Option<u32> {
    registry.state_id_or_default("minecraft:composter", &[("level", "0")])
}

impl State {
    /// Carries out what a plugin asked of the composter at `pos`; `None` empties it.
    pub(super) fn apply_composter(&mut self, world: &str, pos: Pos, writes: Option<&[SlotWrite]>) {
        let chunks = self.chunks.get(world);
        let Some(level) = chunks.and_then(|c| composter::level_at(c, pos)) else {
            return;
        };
        let items = &self.inventories.data;
        let stack = match writes {
            None => None,
            Some(writes) => {
                let Some(write) = writes.iter().find(|w| w.slot == 0) else {
                    return;
                };
                if write.seen != held(items, level) {
                    return;
                }
                write.stack.clone()
            }
        };
        match (asked(items, level, stack.as_ref(), false), stack) {
            (Ok(Asked::Nothing), _) => {}
            (Ok(Asked::Take), _) => self.take_compost(world, pos),
            // What the composter no longer takes drops there, so that no item is lost.
            (_, Some(stack)) => self.compost(world, pos, stack),
            (_, None) => {}
        }
    }

    /// Puts one item into the composter at `pos`, by the plugin that claims it or else by the
    /// rules of its provider. An item that no composter takes there drops.
    pub(crate) fn compost(&mut self, world: &str, pos: Pos, stack: ItemStack) {
        let chunks = self.chunks.get(world);
        if chunks.is_none_or(|c| composter::level_at(c, pos).is_none()) {
            return self.drop_from_block(world, pos, stack);
        }
        match self.compost_claimed(world, pos, &stack.kind.name) {
            Some(true) => return,
            Some(false) => return self.drop_from_block(world, pos, stack),
            None => {}
        }
        let chunks = self.chunks.get_mut(world);
        let fed = chunks.and_then(|c| composter::click(c, pos, &stack));
        match fed {
            Some(reaction) => self.react_in(world, reaction),
            None => self.drop_from_block(world, pos, stack),
        }
    }

    fn take_compost(&mut self, world: &str, pos: Pos) {
        let chunks = self.chunks.get(world);
        let Some(state) = chunks.and_then(|c| emptied(c.registry()?)) else {
            return;
        };
        let emptied = Reaction {
            blocks: vec![(pos, state)],
            ..Reaction::default()
        };
        self.react_in(world, emptied);
    }
}
