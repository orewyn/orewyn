//! Inventories and containers: the instance owns every slot, and a click of a client is only a
//! request ([ADR 0246](../../../../docs/adr/0246-the-instance-owns-every-inventory.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::item::{ContainerData, ItemData, ItemStack, Maps, RecipeBook};
use crate::model::{
    ClientAction, CreativeItem, Experience, PlayerCommand, SavedItems, SavedPlayer,
};
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod allowed;
mod book;
mod campfire;
pub(crate) mod click;
mod clicking;
mod consume;
pub(crate) mod container;
mod equip;
mod experience;
mod furnace;
mod give;
mod hand;
mod held;
mod layout;
mod loot;
mod outside;
mod pick;
mod place;
mod screen;
mod signal;
mod spots;
pub(crate) mod transfer;
mod view;

pub(crate) use furnace::Furnaces;
use layout::Open;
pub(crate) use outside::Before;

/// The slots of the player's window: result, grid, armour, main, hotbar, off hand.
pub(crate) const OWN: usize = 46;
/// The first hotbar slot of the player's window.
const HOTBAR: usize = 36;
/// The off hand slot of the player's window.
const OFF_HAND: usize = 45;
/// The slots that a player wears.
const WORN: std::ops::Range<usize> = 5..9;
/// The slots of an ender chest.
const ENDER: usize = 27;

/// What one player carries.
#[derive(Debug)]
pub(crate) struct Inventory {
    pub own: Vec<Option<ItemStack>>,
    pub ender: Vec<Option<ItemStack>>,
    /// The output and the grid of an open crafting table, or of a station.
    pub table: Vec<Option<ItemStack>>,
    pub cursor: Option<ItemStack>,
    pub selected: u8,
    pub open: Option<Open>,
    pub drag: click::Drag,
    /// The number of the last container window.
    pub windows: i32,
    pub experience: Experience,
    pub book: RecipeBook,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            own: vec![None; OWN],
            ender: vec![None; ENDER],
            table: vec![None; 10],
            cursor: None,
            selected: 0,
            open: None,
            drag: click::Drag::default(),
            windows: 0,
            experience: Experience::default(),
            book: RecipeBook::default(),
        }
    }
}

impl Inventory {
    pub(crate) fn held(&self) -> Option<&ItemStack> {
        self.own.get(HOTBAR + usize::from(self.selected))?.as_ref()
    }

    fn saved(&self) -> SavedItems {
        let list = |slots: &[Option<ItemStack>], skip: usize| {
            slots
                .iter()
                .enumerate()
                .skip(skip)
                .filter_map(|(i, s)| Some((u8::try_from(i).ok()?, s.clone()?)))
                .collect()
        };
        SavedItems {
            // The first five slots are the crafting grid, which a leave empties.
            inventory: list(&self.own, 5),
            ender: list(&self.ender, 0),
            selected: self.selected,
        }
    }

    fn restore(&mut self, saved: &SavedItems) {
        for (slot, stack) in &saved.inventory {
            if let Some(s) = self.own.get_mut(usize::from(*slot)) {
                *s = Some(stack.clone());
            }
        }
        for (slot, stack) in &saved.ender {
            if let Some(s) = self.ender.get_mut(usize::from(*slot)) {
                *s = Some(stack.clone());
            }
        }
        self.selected = saved.selected.min(8);
    }
}

/// What the kernel keeps about items.
#[derive(Debug, Default)]
pub(crate) struct Inventories {
    pub data: Arc<ItemData>,
    pub maps: Option<Arc<dyn Maps>>,
    pub players: BTreeMap<EntityId, Inventory>,
    pub furnaces: Furnaces,
    /// The campfires with food that still cooks.
    pub campfires: BTreeMap<(String, Pos), ContainerData>,
}

impl State {
    pub(crate) fn inventory(&mut self, player: EntityId) -> &mut Inventory {
        self.inventories.players.entry(player).or_default()
    }

    /// Gives a player who joins what it carried and its experience, and shows them.
    pub(crate) fn join_inventory(&mut self, player: EntityId, saved: Option<&SavedPlayer>) {
        if let Some(experience) = saved.map(|s| s.experience) {
            self.inventory(player).experience = experience;
            self.send_experience(player);
        }
        self.join_book(player, saved.map(|s| &s.recipes));
        let saved = saved.map(|s| &s.items);
        let inventory = self.inventory(player);
        if let Some(saved) = saved {
            inventory.restore(saved);
        }
        let selected = inventory.selected;
        // A new player has nothing, which its client knows.
        if saved.is_some_and(|s| !s.inventory.is_empty() || s.selected != 0) {
            self.send_command(player, PlayerCommand::HeldSlot(selected));
            self.show_window(player);
        }
    }

    /// Whether a player wears something to glide with, which its next damage does not break.
    pub(crate) fn can_glide(&mut self, player: EntityId) -> bool {
        self.inventory(player).own[WORN].iter().flatten().any(|s| {
            let kind = &s.kind;
            // ponytail: a changed `glider` component of the stack is not read. Upgrade path:
            // typed components, with the item components of 0.3.
            kind.glider && (kind.max_damage == 0 || s.damage + 1 < kind.max_damage)
        })
    }

    /// What is saved of a player's items.
    pub(crate) fn saved_items(&self, player: EntityId) -> SavedItems {
        self.inventories
            .players
            .get(&player)
            .map(Inventory::saved)
            .unwrap_or_default()
    }

    /// Sends the inventory again after the client may have taken an item out of its hand on its
    /// own. An empty hand has nothing to lose.
    pub(crate) fn resend_if_holding(&mut self, player: EntityId) {
        if self.inventory(player).held().is_some() {
            self.show_window(player);
        }
    }

    /// Takes the actions that only move items and raise no event. Returns whether the action
    /// was one of those.
    pub(crate) fn item_action(&mut self, player: EntityId, action: &ClientAction) -> bool {
        match action {
            ClientAction::HeldSlot(slot) => {
                self.inventory(player).selected = (*slot).min(8);
                // It raises an event too.
                return false;
            }
            ClientAction::CreativeSlot { slot, item } => {
                self.creative_slot(player, *slot, item.as_ref());
            }
            ClientAction::ContainerClosed(window) => self.client_closed(player, *window),
            ClientAction::ContainerButton { window, button } => {
                self.container_button(player, *window, *button);
            }
            ClientAction::SwapHands => {
                let inventory = self.inventory(player);
                let held = HOTBAR + usize::from(inventory.selected);
                inventory.own.swap(held, OFF_HAND);
                if inventory.own[held].is_some() || inventory.own[OFF_HAND].is_some() {
                    self.show_window(player);
                }
            }
            ClientAction::Drop { all } => self.drop_held(player, *all),
            ClientAction::ReleaseItem => {
                self.lower_shield(player);
                self.stop_eating(player);
            }
            _ => return self.book_action(player, action),
        }
        true
    }

    /// The only way an item comes from a client: a creative client filled a slot.
    fn creative_slot(&mut self, player: EntityId, slot: i16, item: Option<&CreativeItem>) {
        if self.game_mode(player) != crate::model::GameMode::Creative {
            return self.show_window(player);
        }
        let stack = item.and_then(|c| {
            let kind = self.inventories.data.table.by_id(c.item)?;
            let count = u8::try_from(c.count.clamp(0, i32::from(kind.max_stack))).ok()?;
            let mut stack = ItemStack::new(kind, count)?;
            stack.damage = c.damage.min(kind.max_damage);
            if c.components.len() <= crate::model::item::MAX_COMPONENT_BYTES {
                stack.components = c.components.clone().into();
            }
            Some(stack)
        });
        // -1 is a drop into the world.
        if slot == -1 {
            // Vanilla throttles these too: a client makes them out of nothing.
            if let Some(stack) = stack
                && self.entities.drops.allow_creative(player, self.tick)
            {
                self.count_drop(player, &stack);
                self.throw_item(player, stack);
            }
            return;
        }
        let at = usize::try_from(slot).ok().filter(|s| (1..OWN).contains(s));
        if let Some(s) = at.and_then(|at| self.inventory(player).own.get_mut(at)) {
            *s = stack;
        }
    }
}
