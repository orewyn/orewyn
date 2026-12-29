//! A plugin menu with slots that the player may fill and empty. It is an inventory screen
//! with no block: the kernel holds what the player puts in, and gives it back when the
//! screen closes ([ADR-0444](../../../../docs/adr/ADR-0444-open-menu-slots.md)).

use std::borrow::Cow;

use crate::model::item::{ClickMode, ItemStack, SlotClick};
use crate::model::{ClientAction, Menu, MenuClick, MenuId, PlayerCommand, Text};

use super::Inventory;
use super::container::Kind;
use super::layout::{self, Open};
use super::shop;
use super::vehicle::FIRST_WINDOW;
use crate::kernel::inventory::Holding;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The menu of an open screen and what the player put into its open slots.
#[derive(Debug)]
pub(crate) struct PluginMenu {
    menu: Menu,
    /// One for each slot of the menu; only an open one is ever filled.
    pub(super) slots: Vec<Option<ItemStack>>,
    /// Whether its close is the plugin's doing, which raises no `menu-closed`.
    quiet: bool,
}

impl PluginMenu {
    /// The filled slots, by number.
    pub(crate) fn held(&self) -> (MenuId, Vec<(u8, ItemStack)>) {
        let slots = (0_u8..).zip(&self.slots);
        let held = slots.filter_map(|(i, s)| Some((i, s.clone()?)));
        (self.menu.id.clone(), held.collect())
    }
}

/// Takes the menu away as its screen closes: what to give back, and the menu that
/// `menu-closed` has to name.
pub(super) fn take(menu: &mut Option<PluginMenu>) -> (Vec<ItemStack>, Option<MenuId>) {
    let Some(menu) = menu.take() else {
        return (Vec::new(), None);
    };
    let id = (!menu.quiet).then_some(menu.menu.id);
    (menu.slots.into_iter().flatten().collect(), id)
}

/// Lets the menu close with no `menu-closed`.
pub(super) fn hush(inventory: &mut Inventory) -> &mut Inventory {
    if let Some(shop) = &mut inventory.shop {
        shop.hush();
    }
    if let Some(menu) = &mut inventory.menu {
        menu.quiet = true;
    }
    inventory
}

impl State {
    /// Takes the menu commands that concern a screen that the kernel holds. Returns the
    /// command if the edge has to see it too.
    pub(crate) fn plugin_menu(
        &mut self,
        player: EntityId,
        command: PlayerCommand,
    ) -> Option<PlayerCommand> {
        match command {
            PlayerCommand::OpenMenu(menu) if !menu.open.is_empty() => {
                self.open_menu_screen(player, *menu);
                return None;
            }
            // A menu with no open slot takes the screen, which the edge holds.
            PlayerCommand::OpenMenu(ref menu) => {
                let same = self.menu_id(player) == Some(&menu.id);
                self.end_menu(player, same, false);
            }
            PlayerCommand::CloseMenu(ref id) if self.menu_id(player) == Some(id) => {
                self.end_menu(player, true, true);
            }
            _ => {}
        }
        Some(command)
    }

    /// The number of the open menu, with open slots or with offers.
    pub(super) fn menu_id(&self, player: EntityId) -> Option<&MenuId> {
        let inventory = self.inventories.players.get(&player)?;
        let menu = inventory.menu.as_ref().map(|m| &m.menu.id);
        menu.or_else(|| inventory.shop.as_ref().map(shop::Shop::id))
    }

    /// Closes the screen of a menu, if the player has one open.
    fn end_menu(&mut self, player: EntityId, quiet: bool, tell: bool) {
        if self.menu_id(player).is_none() {
            return;
        }
        if quiet {
            hush(self.inventory(player));
        }
        self.close_screen(player, tell);
    }

    /// Opens a menu with open slots, or changes the one with this number that the player has
    /// open, which keeps what lies in the slots that stay open.
    fn open_menu_screen(&mut self, player: EntityId, menu: Menu) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        // A dead player can click nothing, and the screen would outlive the respawn.
        if self.deaths.is_dead(player) {
            return;
        }
        let held = self.inventories.players.get(&player);
        let same = held
            .and_then(|i| i.menu.as_ref())
            .is_some_and(|m| m.menu.id == menu.id);
        if !same {
            // A trade screen with this number gives way with no `menu-closed`.
            if self.menu_id(player) == Some(&menu.id) {
                hush(self.inventory(player));
            }
            self.close_screen(player, false);
        }
        let inventory = self.inventory(player);
        let old = inventory.menu.take();
        let redraw = old.as_ref().is_none_or(|o| {
            (o.menu.rows, o.menu.screen, &o.menu.title) != (menu.rows, menu.screen, &menu.title)
        });
        let mut slots = vec![None; usize::from(menu.slots())];
        let mut left = Vec::new();
        for (i, stack) in old.into_iter().flat_map(|o| o.slots).enumerate() {
            match slots.get_mut(i).filter(|_| menu.open.contains(i)) {
                Some(slot) => *slot = stack,
                None => left.extend(stack),
            }
        }
        // The client opens a new screen only for a new window number.
        if redraw {
            inventory.windows = (inventory.windows + 1) % 100;
        }
        inventory.drag = super::click::Drag::default();
        inventory.open = Some(Open {
            window: FIRST_WINDOW + inventory.windows,
            world,
            used: [0; 3],
            kind: Kind::Menu {
                slots: menu.slots(),
                open: menu.open,
            },
            at: Vec::new(),
            vehicle: None,
            free: true,
            claimed: false,
            choice: None,
        });
        inventory.menu = Some(PluginMenu {
            menu,
            slots,
            quiet: false,
        });
        for stack in left {
            self.store_or_drop(player, stack);
        }
        self.show_window(player);
    }

    /// The screen's name and title, and the plugin menu that it shows.
    pub(super) fn heading(
        &self,
        player: EntityId,
        open: Option<&Open>,
    ) -> (Option<Cow<'static, str>>, Text, Option<MenuId>) {
        let inventory = self.inventories.players.get(&player);
        let menu = inventory.and_then(|i| i.menu.as_ref()).map(|m| &m.menu);
        match (open, menu) {
            (Some(open), Some(menu)) if matches!(open.kind, Kind::Menu { .. }) => (
                Some(menu.screen_name()),
                menu.title.clone(),
                Some(menu.id.clone()),
            ),
            (Some(open), _) => {
                let (name, mut title) = layout::menu(open);
                let named = match open.vehicle {
                    Some(Holding::Cart(number)) => self.cart_name(&open.world, number),
                    Some(Holding::Boat(number)) => self.boat_name(&open.world, number),
                    _ => None,
                };
                title = named.unwrap_or(title);
                let mut id = None;
                if let Kind::Merchant(villager) = open.kind {
                    let shop = inventory.and_then(|i| i.shop.as_ref());
                    id = shop.map(|s| s.id().clone());
                    let named = shop.map(|s| s.title().clone());
                    title = named
                        .or_else(|| self.merchant_title(villager))
                        .unwrap_or(title);
                }
                (Some(Cow::Borrowed(name)), title, id)
            }
            (None, _) => (None, Text::default(), None),
        }
    }

    /// Puts what the plugin shows into the locked slots of a window.
    pub(super) fn show_locked(&self, player: EntityId, window: &mut [Option<ItemStack>]) {
        let inventory = self.inventories.players.get(&player);
        let Some(menu) = inventory.and_then(|i| i.menu.as_ref()) else {
            return;
        };
        for item in &menu.menu.items {
            if let Some(slot) = window.get_mut(usize::from(item.slot)) {
                *slot = Some(item.stack.clone());
            }
        }
    }

    /// Raises `menu-click` for a click on a slot of the menu, after it moved what it moves.
    pub(super) fn menu_clicked(&mut self, player: EntityId, click: SlotClick) {
        let shift = match click.mode {
            ClickMode::Pickup => false,
            ClickMode::QuickMove => true,
            _ => return,
        };
        let inventory = self.inventories.players.get(&player);
        let Some(menu) = inventory.and_then(|i| i.menu.as_ref()) else {
            return;
        };
        let Ok(slot) = u8::try_from(click.slot) else {
            return;
        };
        if slot >= menu.menu.slots() {
            return;
        }
        let click = MenuClick {
            menu: menu.menu.id.clone(),
            slot,
            button: u8::try_from(click.button).unwrap_or(0),
            shift,
        };
        self.raise_screen(player, ClientAction::MenuClick(click));
    }
}
