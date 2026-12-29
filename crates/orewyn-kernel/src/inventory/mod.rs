//! Inventories and containers: the instance owns every slot, and a click of a client is only a
//! request ([ADR-0175](../../../../docs/adr/ADR-0175-the-instance-owns-every-inventory.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::item::{ContainerData, ItemData, ItemStack, RecipeBook};
use crate::model::{Experience, PlayerCommand, SavedItems, SavedPlayer};
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::{store::EntityId, tick::State};

mod actions;
mod allowed;
pub(crate) mod anvil;
mod book;
mod brewing;
mod bundle;
mod campfire;
mod claimed;
pub(crate) mod click;
mod clicking;
mod compass;
pub(crate) mod composter_slot;
mod consume;
pub(crate) mod container;
mod crafter;
pub(crate) mod display;
mod enchanting;
pub(crate) mod enchantments;
mod equip;
mod experience;
mod furnace;
mod give;
mod hand;
mod held;
mod kind;
mod layout;
mod lectern;
mod loot;
mod merchant;
mod mount;
mod outside;
mod payment;
mod pick;
mod place;
mod plugin_menu;
mod record;
mod screen;
mod shop;
mod show;
pub(crate) mod signal;
mod spots;
mod station;
mod told;
pub(crate) mod transfer;
mod valid;
mod vehicle;
mod vehicle_loot;
mod view;
pub(crate) mod worn;

pub(crate) use brewing::{Stand, Stands};
pub(crate) use container::{Kind, resolve};
pub use crafter::craft_grid;
pub(crate) use furnace::{Active, Furnaces};
pub(crate) use held::Emptied;
pub(crate) use layout::Open;
pub(crate) use loot::unpack_loot;
mod fill_asked;
pub(crate) use fill_asked::Fill;
pub use fill_asked::FillTarget;
pub(crate) use outside::Before;
pub(crate) use vehicle::Holding;
pub(crate) use view::change_slots;

/// The slots of the player's window: result, grid, armour, main, hotbar, off hand.
pub(crate) const OWN: usize = 46;
/// The first hotbar slot of the player's window.
pub(crate) const HOTBAR: usize = 36;
/// The off hand slot of the player's window.
pub(crate) const OFF_HAND: usize = 45;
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
    /// The bundle that the player scrolled in, as it was then, and the stack it picked.
    pub picked: Option<(ItemStack, usize)>,
    /// The bundle that is being emptied by using it.
    pub emptying: Option<bundle::Emptying>,
    /// What the player typed in the name field of an anvil.
    pub anvil_name: String,
    pub open: Option<Open>,
    pub drag: click::Drag,
    pub menu: Option<plugin_menu::PluginMenu>,
    /// The offers of the open trade screen, if a plugin opened it.
    pub shop: Option<shop::Shop>,
    /// The number of the last container window.
    pub windows: i32,
    pub experience: Experience,
    pub book: RecipeBook,
    /// The attributes that the client was told its items change.
    pub attributes: Vec<crate::model::AttributeState>,
    /// The attribute base values that plugins set.
    pub bases: BTreeMap<&'static str, f64>,
    /// The attribute modifiers that plugins added, which last as `bases` do.
    pub modifiers: crate::model::Modifiers,
    /// Where the boots last did something.
    pub(crate) footing: enchantments::Footing,
    /// What sits on the shoulders, which the player takes with it and is saved with.
    pub shoulders: crate::model::Shoulders,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            own: vec![None; OWN],
            ender: vec![None; ENDER],
            table: vec![None; 10],
            cursor: None,
            selected: 0,
            picked: None,
            emptying: None,
            anvil_name: String::new(),
            open: None,
            drag: click::Drag::default(),
            menu: None,
            shop: None,
            windows: 0,
            experience: Experience::default(),
            book: RecipeBook::default(),
            attributes: Vec::new(),
            bases: BTreeMap::new(),
            modifiers: crate::model::Modifiers::default(),
            footing: enchantments::Footing::default(),
            shoulders: Default::default(),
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

    pub(crate) fn restore(&mut self, saved: &SavedItems) {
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
    pub maps: Option<Arc<crate::kernel::maps::MapShelf>>,
    pub players: BTreeMap<EntityId, Inventory>,
    pub furnaces: Furnaces,
    pub stands: Stands,
    /// The campfires with food that still cooks.
    pub campfires: BTreeMap<(String, Pos), ContainerData>,
    pub flow: crate::kernel::item_flow::ItemFlow,
    /// What waits for plugins to decide on it.
    pub asked: crate::kernel::item_events::ItemEvents,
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
}
