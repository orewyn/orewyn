//! The held item: what using it costs.

use crate::model::item::ItemStack;
use crate::model::{Deed, DeedItem, EquipmentSlot, Hand};

use super::{HOTBAR, Inventory, OFF_HAND, click};

/// The first slot above the hotbar, and the slots of the hotbar.
const MAIN: usize = 9;
const HOTBAR_SLOTS: usize = 9;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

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

    /// Costs the tool in a hotbar slot durability; it breaks when none is left.
    /// Returns the name of a tool that broke.
    pub(crate) fn wear(&mut self, hotbar: u8, cost: u32) -> Option<String> {
        let slot = self.own.get_mut(HOTBAR + usize::from(hotbar))?;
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
        let order = [OFF_HAND]
            .into_iter()
            .chain(HOTBAR..HOTBAR + HOTBAR_SLOTS)
            .chain(MAIN..HOTBAR);
        order.into_iter().find(|&at| {
            let held = self.own.get(at).and_then(Option::as_ref);
            held.is_some_and(|s| s.kind.name == "minecraft:arrow")
        })
    }

    /// Takes one item out of a slot.
    pub(crate) fn take_one(&mut self, at: usize) -> Option<ItemStack> {
        click::split(self.own.get_mut(at)?, 1)
    }

    /// Takes one item from what a hand holds, and returns it.
    pub(crate) fn use_one_of(&mut self, hand: Hand, hotbar: u8) -> Option<ItemStack> {
        let at = match hand {
            Hand::Main => HOTBAR + usize::from(hotbar),
            Hand::Off => OFF_HAND,
        };
        click::split(self.own.get_mut(at)?, 1)
    }

    /// Puts `stack` into what a hand holds.
    pub(crate) fn set_held(&mut self, hand: Hand, hotbar: u8, stack: Option<ItemStack>) {
        let at = match hand {
            Hand::Main => HOTBAR + usize::from(hotbar),
            Hand::Off => OFF_HAND,
        };
        if let Some(slot) = self.own.get_mut(at) {
            *slot = stack;
        }
    }

    /// Takes one item from a hotbar slot.
    pub(crate) fn use_one(&mut self, hotbar: u8) {
        if let Some(slot) = self.own.get_mut(HOTBAR + usize::from(hotbar)) {
            let _ = click::split(slot, 1);
        }
    }
}

impl State {
    /// Costs the tool in a hotbar slot durability, and counts and tells of it.
    pub(crate) fn wear_held(&mut self, player: EntityId, hotbar: u8, cost: u32) {
        let held = self.inventory(player).hotbar(hotbar).cloned();
        let cost = held
            .as_ref()
            .map_or(cost, |h| self.unspared(player, h, cost));
        let worn = held.filter(|h| cost > 0 && h.kind.max_damage > 0).map(|h| {
            let left = h
                .kind
                .max_damage
                .saturating_sub(h.damage.saturating_add(cost));
            let item = DeedItem {
                name: h.kind.name.clone(),
                count: h.count,
            };
            (item, left)
        });
        let broke = self.inventory(player).wear(hotbar, cost);
        self.count_broken(player, broke);
        if let Some((item, left)) = worn {
            let delta = i32::try_from(cost).map_or(i32::MIN, |c| -c);
            self.deed(player, || Deed::Durability { item, left, delta });
        }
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

    /// Turns one item of a hotbar slot into one of another, such as a bucket into a filled
    /// one. A name that no item has leaves the slot as it is.
    pub(crate) fn replace_one(&mut self, player: EntityId, hotbar: u8, item: &str) {
        let Some(stack) = self
            .inventories
            .data
            .table
            .get(item)
            .and_then(|kind| ItemStack::new(kind, 1))
        else {
            tracing::warn!(item, "no such item");
            return;
        };
        let inventory = self.inventory(player);
        let slot = inventory.own.get_mut(HOTBAR + usize::from(hotbar));
        match slot {
            Some(slot) if slot.as_ref().is_some_and(|s| s.count == 1) => *slot = Some(stack),
            Some(_) => {
                inventory.use_one(hotbar);
                self.store_or_drop(player, stack);
            }
            None => {}
        }
    }
}
