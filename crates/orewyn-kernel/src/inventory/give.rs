//! Putting items into an inventory from outside: commands, broken containers, what a closed
//! screen leaves.

use std::sync::Arc;

use orewyn_shared::world::facts::Facts;

use crate::kernel::item_flow::Cause;
use crate::model::CreativeItem;
use crate::model::item::{ItemStack, keeps_components};

use super::claimed::packed;
use super::click::moves::fill;
use super::click::{Rule, Slot};
use super::{HOTBAR, Inventory, OFF_HAND, OWN};
use crate::kernel::item_events::{DROP, DropFrom};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The main part and the hotbar, in the order that vanilla fills them.
pub(super) fn order() -> Vec<usize> {
    (HOTBAR..OFF_HAND).chain(9..HOTBAR).collect()
}

/// Which stacks to count or take.
pub(crate) enum Wanted {
    Any,
    Item(i32),
    Predicate(String, Arc<dyn Facts>),
}

impl Wanted {
    fn takes(&self, stack: &ItemStack) -> bool {
        match self {
            Self::Any => true,
            Self::Item(id) => stack.kind.id == *id,
            Self::Predicate(text, facts) => facts
                .item_matches(text, &packed([(0, stack)]))
                .is_ok_and(|passes| passes),
        }
    }
}

impl Inventory {
    /// Whether [`State::store`] would take at least one item of `stack`.
    pub(crate) fn fits(&self, stack: &ItemStack) -> bool {
        let room = |at: usize| match self.own.get(at) {
            Some(Some(there)) => there.same_as(stack) && there.count < there.kind.max_stack,
            Some(None) => true,
            None => false,
        };
        order().into_iter().any(room)
    }
}

impl State {
    /// Puts a stack into the inventory. Returns what did not fit.
    pub(crate) fn store(&mut self, player: EntityId, stack: ItemStack) -> Option<ItemStack> {
        let data = Arc::clone(&self.inventories.data);
        let inventory = self.inventory(player);
        let mut slots: Vec<Slot> = std::mem::take(&mut inventory.own)
            .into_iter()
            .map(|stack| Slot {
                stack,
                rule: Rule::Any,
            })
            .collect();
        let mut left = Some(stack);
        fill(&mut slots, &order(), &mut left, &data.recipes);
        inventory.own = slots.into_iter().map(|s| s.stack).collect();
        debug_assert_eq!(inventory.own.len(), OWN);
        left
    }

    /// Puts a stack into the inventory; what does not fit drops at the player's feet.
    pub(crate) fn store_or_drop(&mut self, player: EntityId, stack: ItemStack) {
        if let Some(left) = self.store(player, stack) {
            self.throw_item(player, left);
        }
    }

    /// What `/clear` is to take: an item by name, or what an item predicate passes, such as
    /// `#minecraft:planks`.
    pub(crate) fn wanted(&self, written: &str) -> Result<Wanted, String> {
        if let Some(kind) = self.inventories.data.table.get(written) {
            return Ok(Wanted::Item(kind.id));
        }
        let facts = self.worlds.facts();
        match facts.filter(|_| written.starts_with(['#', '*']) || written.contains('[')) {
            // No item is only the check of the predicate itself.
            Some(facts) => facts
                .item_matches(written, &[])
                .map(|_| Wanted::Predicate(written.into(), facts)),
            None => Err(format!("Unknown item '{written}'")),
        }
    }

    /// The filled slots that `take_items` and `count_items` see, holding what is wanted.
    fn holding(
        &mut self,
        player: EntityId,
        wanted: &Wanted,
    ) -> impl Iterator<Item = &mut Option<ItemStack>> {
        let inventory = self.inventory(player);
        let slots = inventory.own.iter_mut().skip(1);
        slots
            .chain([&mut inventory.cursor])
            .filter(move |slot| slot.as_ref().is_some_and(|s| wanted.takes(s)))
    }

    /// How many of what is wanted the player holds.
    pub(crate) fn count_items(&mut self, player: EntityId, wanted: &Wanted) -> u32 {
        self.holding(player, wanted)
            .filter_map(|slot| slot.as_ref())
            .map(|s| u32::from(s.count))
            .sum()
    }

    /// Takes up to `most` of the wanted items from anywhere in the inventory.
    /// Returns how many went.
    pub(crate) fn take_items(&mut self, player: EntityId, wanted: &Wanted, most: u32) -> u32 {
        let mut taken = 0;
        for slot in self.holding(player, wanted) {
            let count = u8::try_from(most - taken).unwrap_or(u8::MAX);
            let got = super::click::split(slot, count);
            taken += got.map_or(0, |s| u32::from(s.count));
        }
        taken
    }

    /// The drop key: throws one item of the held stack, or all of it. The client took it out
    /// on its own, so the inventory is sent again.
    pub(super) fn drop_held(&mut self, player: EntityId, all: bool) {
        let inventory = self.inventory(player);
        let Some(held) = inventory.held() else {
            return;
        };
        let item = held.kind.name.clone();
        let count = if all { held.count } else { 1 };
        let slot = HOTBAR + usize::from(inventory.selected);
        if self.game_mode(player) == crate::model::GameMode::Spectator {
            self.show_window(player);
        } else if self.watched(DROP) {
            self.hold_drop(player, &item, count, DropFrom::Key { slot, all });
        } else {
            self.drop_slot(player, slot, all);
        }
    }

    pub(crate) fn drop_slot(&mut self, player: EntityId, slot: usize, all: bool) {
        let count = if all { u8::MAX } else { 1 };
        let own = &mut self.inventory(player).own;
        if let Some(stack) = own
            .get_mut(slot)
            .and_then(|s| super::click::split(s, count))
        {
            self.count_drop(player, &stack);
            self.throw_item(player, stack);
        }
        self.show_window(player);
    }

    /// The only way an item comes from a client: a creative client filled a slot.
    pub(super) fn creative_slot(
        &mut self,
        player: EntityId,
        slot: i16,
        item: Option<&CreativeItem>,
    ) {
        // -1 is a drop into the world.
        let at = usize::try_from(slot).ok().filter(|s| (1..OWN).contains(s));
        // A client that moves a stack empties one slot and fills another, so both are
        // refused for a stack that cannot be kept: it stays where it is.
        let there = at.and_then(|at| self.inventory(player).own.get(at)?.as_ref());
        let refused = there.is_some_and(|s| !keeps_components(&s.components))
            || item.is_some_and(|c| !keeps_components(&c.components));
        if refused || self.game_mode(player) != crate::model::GameMode::Creative {
            return self.show_window(player);
        }
        let stack = item.and_then(|c| {
            let kind = self.inventories.data.table.by_id(c.item)?;
            let count = u8::try_from(c.count.clamp(0, i32::from(kind.max_stack))).ok()?;
            let mut stack = ItemStack::new(kind, count)?;
            stack.damage = c.damage.min(kind.max_damage);
            stack.components = c.components.clone().into();
            Some(stack)
        });
        if slot == -1 {
            // Vanilla throttles these too: a client makes them out of nothing.
            if let Some(stack) = stack
                && self.entities.drops.allow_creative(player, self.tick)
            {
                if self.watched(DROP) {
                    let (item, count) = (stack.kind.name.clone(), stack.count);
                    self.hold_drop(player, &item, count, DropFrom::Creative(stack));
                } else {
                    self.count_drop(player, &stack);
                    self.making(Cause::Creative, |st| st.throw_item(player, stack));
                }
            }
            return;
        }
        self.player_flow(player, None, Cause::Creative);
        if let Some(s) = at.and_then(|at| self.inventory(player).own.get_mut(at)) {
            *s = stack;
        }
    }
}
