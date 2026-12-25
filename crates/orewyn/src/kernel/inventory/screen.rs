//! Opening, clicking and closing inventory screens.

use crate::model::item::ItemStack;
use crate::model::{ClientAction, OpenedContainer, PlayerCommand};
use crate::model::{Deed, Station};
use orewyn_shared::world::behaviour::Pos;

use super::allowed::Allowed;
use super::cart::FIRST_WINDOW;
use super::click::Drag;
use super::container::Kind;
use super::layout::Open;
use super::payment::PAYMENT;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Opens the screen of the block at `pos`, if it has one, after the plugins that watch
    /// `container-open`.
    pub(crate) fn open_container(&mut self, player: EntityId, pos: Pos) -> bool {
        let Some(world) = self.members.get(&player) else {
            return false;
        };
        let kind = self.container_at(world, pos).map(|c| c.0);
        if kind.is_none_or(|k| !k.has_screen() || k == Kind::Lectern && !self.has_book(world, pos))
        {
            return false;
        }
        if !self.raise_screen(player, ClientAction::ContainerOpen(pos)) {
            self.open_now(player, pos);
        }
        true
    }

    fn open_now(&mut self, player: EntityId, pos: Pos) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let Some((kind, at)) = self.container_at(&world, pos) else {
            return;
        };
        // A plugin may have held the screen back until the book was gone.
        if kind == Kind::Lectern && !self.has_book(&world, pos) {
            return;
        }
        self.close_screen(player, false);
        self.count_use_of_block(player, pos);
        for &half in &at {
            if let Some(table) = self.unpack_loot(&world, half, kind) {
                self.deed(player, || Deed::ContainerLoot(table));
            }
        }
        let lid = (world.clone(), at.clone());
        let inventory = self.inventory(player);
        inventory.windows = (inventory.windows + 1) % 100;
        inventory.open = Some(Open {
            window: FIRST_WINDOW + inventory.windows,
            world,
            used: pos,
            kind,
            at,
            cart: None,
            free: false,
            choice: None,
        });
        self.move_lid(&lid.0, &lid.1, self.viewers(&lid.0, &lid.1), true);
        self.show_window(player);
    }

    /// Opens a working station for a plugin, with no block: what it holds goes back to the
    /// player when it closes, and no `container-open` or `container-close` is raised.
    pub(crate) fn open_station(&mut self, player: EntityId, station: Station) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        self.close_screen(player, false);
        let inventory = self.inventory(player);
        inventory.windows = (inventory.windows + 1) % 100;
        inventory.open = Some(Open {
            window: FIRST_WINDOW + inventory.windows,
            world,
            used: [0; 3],
            kind: match station {
                Station::Crafting => Kind::Crafting,
                Station::Stonecutter => Kind::Stonecutter,
                Station::Cartography => Kind::Cartography,
                Station::Smithing => Kind::Smithing,
                Station::EnderChest => Kind::Ender,
            },
            at: Vec::new(),
            cart: None,
            free: true,
            choice: None,
        });
        self.show_window(player);
    }

    /// The players who have the container at `at` open.
    fn viewers(&self, world: &str, at: &[Pos]) -> usize {
        let open = self
            .inventories
            .players
            .values()
            .filter_map(|i| i.open.as_ref());
        open.filter(|o| o.world == world && o.at == at).count()
    }

    /// Moves the lid of a screen that one player no longer has open.
    fn shut(&mut self, open: &Open) {
        if open.cart.is_some() || open.free {
            return;
        }
        let viewers = self.viewers(&open.world, &open.at);
        self.move_lid(&open.world, &open.at, viewers, false);
    }

    /// The players whose screen shows the block at `pos`, alone or as half of a double chest.
    pub(crate) fn openers(&self, world: &str, pos: Pos) -> usize {
        let players = self.inventories.players.values();
        let open = players.filter_map(|i| i.open.as_ref());
        open.filter(|o| o.world == world && o.at.contains(&pos))
            .count()
    }

    /// The block of the open container window `window`.
    pub(crate) fn open_block(&self, player: EntityId, window: i32) -> Option<Pos> {
        let open = self.inventories.players.get(&player)?.open.as_ref()?;
        (open.window == window && open.cart.is_none() && !open.free).then_some(open.used)
    }

    /// Empties the cursor and the crafting grids into the inventory and closes the container
    /// screen. `tell` closes the screen on the client too.
    pub(crate) fn close_screen(&mut self, player: EntityId, tell: bool) {
        if !self.inventories.players.contains_key(&player) {
            return;
        }
        let inventory = self.inventory(player);
        let open = inventory.open.take();
        inventory.drag = Drag::default();
        // Vanilla drops what still lies in a beacon; it does not go back into the inventory.
        let payment = open
            .as_ref()
            .filter(|o| o.kind == Kind::Beacon)
            .and_then(|_| inventory.table.get_mut(PAYMENT))
            .and_then(Option::take);
        let mut left: Vec<ItemStack> = inventory.cursor.take().into_iter().collect();
        left.extend(inventory.table.iter_mut().skip(1).filter_map(Option::take));
        left.extend(
            inventory
                .own
                .iter_mut()
                .skip(1)
                .take(4)
                .filter_map(Option::take),
        );
        inventory.table.fill(None);
        if let Some(open) = &open {
            self.shut(open);
            // ponytail: plugins hear of the screens of blocks only, as they see no carts.
            if open.cart.is_none() && !open.free {
                let closed = OpenedContainer {
                    window: open.window,
                    block: open.used,
                };
                self.raise_screen(player, ClientAction::ContainerClose(closed));
            }
        }
        let had = !left.is_empty() || payment.is_some();
        if let Some(stack) = payment {
            self.throw_item(player, stack);
        }
        for stack in left {
            self.store_or_drop(player, stack);
        }
        if let Some(open) = &open
            && tell
        {
            self.send_command(player, PlayerCommand::CloseWindow(open.window));
        }
        if had || open.is_some() {
            self.show_window(player);
        }
    }

    /// Empties the cursor of a player who is about to be saved for the last time.
    pub(crate) fn stow(&mut self, uuid: uuid::Uuid) {
        if let Some(entity) = self.players.get(&uuid).copied() {
            // A player who leaves closes nothing that plugins could still act on.
            let inventory = self.inventories.players.get_mut(&entity);
            if let Some(open) = inventory.and_then(|i| i.open.take()) {
                self.shut(&open);
            }
            self.close_screen(entity, false);
        }
    }

    /// The same for every player, before the instance stops.
    pub(crate) fn stow_all(&mut self) {
        let players = self.players.clone();
        for &uuid in players.keys() {
            self.stow(uuid);
        }
    }

    pub(crate) fn client_closed(&mut self, player: EntityId, window: i32) {
        let open = self.inventory(player).open.as_ref().map_or(0, |o| o.window);
        if window == open || window == 0 {
            self.close_screen(player, false);
        }
    }

    /// A button of the open screen: a recipe of a stonecutter, an offer of an enchanting
    /// table, or a page or the book of a lectern.
    pub(crate) fn container_button(&mut self, player: EntityId, window: i32, button: i32) {
        let open = self.inventory(player).open.clone();
        if let Some(open) = open.filter(|o| o.window == window && o.kind == Kind::Enchanting) {
            if self.still_valid(player, &open) {
                self.enchant(player, &open, button);
            }
            return;
        }
        let open = self.inventory(player).open.clone();
        if let Some(open) = open.filter(|o| o.window == window && o.kind == Kind::Lectern) {
            if self.still_valid(player, &open) {
                self.lectern_button(player, &open, button);
            }
            return;
        }
        let data = std::sync::Arc::clone(&self.inventories.data);
        let inventory = self.inventory(player);
        let input = inventory.table.get(1).and_then(Option::as_ref);
        let cuts = input.map_or(0, |i| data.recipes.cuts(i.kind.id).count());
        let choice = u16::try_from(button)
            .ok()
            .filter(|b| usize::from(*b) < cuts);
        let Some(open) = inventory
            .open
            .as_mut()
            .filter(|o| o.window == window && o.kind == Kind::Stonecutter)
        else {
            return;
        };
        if choice.is_some() {
            open.choice = choice;
            self.show_window(player);
        }
    }

    /// Carries out a click, a craft or a drag that no plugin cancelled.
    pub(crate) fn screen_action(&mut self, player: EntityId, action: &ClientAction) {
        match action {
            ClientAction::ContainerClick(click) => self.container_click(player, *click),
            ClientAction::ContainerOpen(pos) => self.open_now(player, *pos),
            ClientAction::PlaceRecipe(place) => self.place_recipe(player, *place),
            ClientAction::ContainerCraft(craft) => {
                self.click_screen(player, craft.click, &Allowed::Craft(craft));
            }
            ClientAction::ContainerDrag(drag) => {
                self.click_screen(player, drag.click, &Allowed::Drag(&drag.slots));
            }
            _ => {}
        }
    }
}
