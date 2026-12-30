//! The held item: what using it costs.

use crate::model::item::ItemStack;
use crate::model::{Deed, EquipmentSlot, Hand};
use orewyn_shared::world::behaviour::Held;

use super::{HOTBAR, Inventory, OFF_HAND, click};
use crate::kernel::projectiles::is_arrow;

/// The first slot above the hotbar, and the slots of the hotbar.
const MAIN: usize = 9;
const HOTBAR_SLOTS: usize = 9;
use crate::kernel::item_events::DAMAGE;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The slot of what a hand holds, the main hand's being the hotbar slot `hotbar`.
pub(super) fn hand_slot(hand: Hand, hotbar: u8) -> usize {
    match hand {
        Hand::Main => HOTBAR + usize::from(hotbar),
        Hand::Off => OFF_HAND,
    }
}

impl Inventory {
    /// The stack in a hotbar slot.
    pub(crate) fn hotbar(&self, hotbar: u8) -> Option<&ItemStack> {
        self.own.get(HOTBAR + usize::from(hotbar))?.as_ref()
    }

    /// The stack that a hand holds.
    pub(crate) fn in_hand(&self, hand: Hand, hotbar: u8) -> Option<&ItemStack> {
        match hand {
            Hand::Main => self.hotbar(hotbar),
            Hand::Off => self.own.get(OFF_HAND)?.as_ref(),
        }
    }

    /// Costs the tool in a slot durability; it breaks when none is left.
    /// Returns the name of a tool that broke.
    pub(crate) fn wear(&mut self, at: usize, cost: u32) -> Option<String> {
        let slot = self.own.get_mut(at)?;
        let held = slot.as_mut()?;
        if cost == 0 || held.kind.max_damage == 0 {
            return None;
        }
        held.damage = held.damage.saturating_add(cost);
        if held.damage >= held.kind.max_damage {
            return slot.take().map(|s| s.kind.name.clone());
        }
        None
    }

    /// The slot of the arrow that a bow takes: the off hand, the hotbar from the left, then
    /// the rest.
    pub(crate) fn arrow_slot(&self) -> Option<usize> {
        let order = std::iter::once(OFF_HAND)
            .chain(HOTBAR..HOTBAR + HOTBAR_SLOTS)
            .chain(MAIN..HOTBAR);
        order.into_iter().find(|&at| {
            let held = self.own.get(at).and_then(Option::as_ref);
            held.is_some_and(|s| is_arrow(&s.kind.name))
        })
    }

    /// Takes one item out of a slot.
    pub(crate) fn take_one(&mut self, at: usize) -> Option<ItemStack> {
        click::split(self.own.get_mut(at)?, 1)
    }

    /// Takes one item from what a hand holds, and returns it.
    pub(crate) fn use_one_of(&mut self, hand: Hand, hotbar: u8) -> Option<ItemStack> {
        self.take_one(hand_slot(hand, hotbar))
    }

    /// Puts `stack` into what a hand holds.
    pub(crate) fn set_held(&mut self, hand: Hand, hotbar: u8, stack: Option<ItemStack>) {
        if let Some(slot) = self.own.get_mut(hand_slot(hand, hotbar)) {
            *slot = stack;
        }
    }

    /// Takes one item from a hotbar slot.
    pub(crate) fn use_one(&mut self, hotbar: u8) {
        let _ = self.take_one(HOTBAR + usize::from(hotbar));
    }
}

impl State {
    /// What the use costs in survival mode.
    pub(crate) fn spend(&mut self, player: EntityId, hotbar: u8, held: Held) {
        self.spend_hand(player, Hand::Main, hotbar, held);
    }

    /// [`Self::spend`] for either hand.
    pub(crate) fn spend_hand(&mut self, player: EntityId, hand: Hand, hotbar: u8, held: Held) {
        match held {
            Held::Keep => return,
            Held::UseOne => {
                let _ = self.inventory(player).use_one_of(hand, hotbar);
            }
            Held::Becomes(item) => {
                self.replace_one(player, hand, hotbar, &item);
                self.bucket_deed(player, item);
            }
            // Only the core's own providers edit an item, and only that of the main hand.
            Held::Edited(edit) => self.edit_one(player, hotbar, &edit),
            Held::Damage(cost) => self.wear_hand(player, hand, hotbar, cost),
        }
        self.show_window(player);
    }

    /// Costs the tool in a hotbar slot durability.
    pub(crate) fn wear_held(&mut self, player: EntityId, hotbar: u8, cost: u32) {
        self.wear_slot(player, HOTBAR + usize::from(hotbar), cost);
    }

    /// Costs the tool that a hand holds durability.
    pub(crate) fn wear_hand(&mut self, player: EntityId, hand: Hand, hotbar: u8, cost: u32) {
        self.wear_slot(player, hand_slot(hand, hotbar), cost);
    }

    /// Costs the tool in a slot durability, less what Unbreaking spares. A plugin that watches
    /// `damage-item` decides first.
    pub(crate) fn wear_slot(&mut self, player: EntityId, at: usize, cost: u32) {
        let Some(held) = self.inventory(player).own.get(at).cloned().flatten() else {
            return;
        };
        let cost = self.unspared(player, &held, cost);
        if cost == 0 || held.kind.max_damage == 0 {
            return;
        }
        if self.watched(DAMAGE) {
            self.hold_damage(player, at, held, cost);
        } else {
            self.spend_durability(player, at, &held, cost);
        }
    }

    /// Takes the durability that the plugins allowed from the same tool: the one in its slot,
    /// which another wear may have changed by now, or one that was moved elsewhere. It does
    /// not break a tool whose event did not say so.
    ///
    /// ponytail: a tool that left the inventory in the same tick is not worn. Upgrade path:
    /// follow the stack to the ground or the container.
    pub(crate) fn apply_wear(
        &mut self,
        player: EntityId,
        slot: usize,
        stack: &ItemStack,
        cost: u32,
        breaks: bool,
    ) -> Result<(), &'static str> {
        let own = &self.inventory(player).own;
        let is_it = |at: &usize| {
            let there = own.get(*at).and_then(Option::as_ref);
            there.is_some_and(|s| s.kind.id == stack.kind.id && s.components == stack.components)
        };
        let at = std::iter::once(slot).chain(0..own.len()).find(is_it);
        let at = at.ok_or("the item is gone")?;
        let held = own.get(at).cloned().flatten().ok_or("the item is gone")?;
        if !breaks && held.damage.saturating_add(cost) >= held.kind.max_damage {
            return Err("it would break, which the event did not say");
        }
        self.spend_durability(player, at, &held, cost);
        self.show_window(player);
        Ok(())
    }

    /// Takes the durability, and counts and tells of it.
    fn spend_durability(&mut self, player: EntityId, at: usize, held: &ItemStack, cost: u32) {
        let damage = held.damage.saturating_add(cost);
        let left = held.kind.max_damage.saturating_sub(damage);
        let item = crate::kernel::advancements::item(held);
        let broke = self.inventory(player).wear(at, cost);
        self.count_broken(player, broke);
        let delta = i32::try_from(cost).map_or(i32::MIN, |c| -c);
        self.deed(player, || Deed::Durability { item, left, delta });
    }

    /// The stack that a hand holds, the main hand's being the hotbar slot `hotbar`.
    pub(crate) fn held_in(
        &mut self,
        player: EntityId,
        hand: Hand,
        hotbar: u8,
    ) -> Option<ItemStack> {
        let inventory = self.inventory(player);
        match hand {
            Hand::Main => inventory.hotbar(hotbar),
            Hand::Off => inventory.shown(EquipmentSlot::OffHand),
        }
        .cloned()
    }

    /// Turns one item of what a hand holds into one of another, such as a bucket into a
    /// filled one. A name that no item has leaves the slot as it is.
    pub(crate) fn replace_one(&mut self, player: EntityId, hand: Hand, hotbar: u8, item: &str) {
        let Some(stack) = self
            .inventories
            .data
            .table
            .get(item)
            .and_then(|kind| ItemStack::new(kind, 1))
        else {
            tracing::warn!(minecraft.item.id = item, "no such item");
            return;
        };
        self.made_flow(&stack, crate::kernel::item_flow::Cause::Crafted);
        let inventory = self.inventory(player);
        let slot = inventory.own.get_mut(hand_slot(hand, hotbar));
        match slot {
            Some(slot) if slot.as_ref().is_some_and(|s| s.count == 1) => *slot = Some(stack),
            Some(_) => {
                let _ = inventory.use_one_of(hand, hotbar);
                self.store_or_drop(player, stack);
            }
            None => {}
        }
    }

    /// Trades the items of the two hands.
    pub(crate) fn swap_hands(&mut self, player: EntityId, hotbar: Option<u8>) {
        self.stop_eating(player);
        let inventory = self.inventory(player);
        let held = HOTBAR + usize::from(hotbar.unwrap_or(inventory.selected));
        inventory.own.swap(held, OFF_HAND);
        if inventory.own[held].is_some() || inventory.own[OFF_HAND].is_some() {
            self.show_window(player);
        }
    }
}
