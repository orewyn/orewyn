//! Opening, clicking and closing inventory screens.

use crate::model::Deed;
use crate::model::item::ItemStack;
use crate::model::{ClientAction, OpenedContainer, PlayerCommand};
use orewyn_shared::world::behaviour::Pos;

use super::allowed::Allowed;
use super::click::Drag;
use super::container::Kind;
use super::layout::Open;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The number of the first container window; plugin menus use the numbers below.
const FIRST_WINDOW: i32 = 101;
/// The farthest that a player stays from the middle of an open container.
const REACH: f64 = 8.0;

impl State {
    /// Opens the screen of the block at `pos`, if it has one, after the plugins that watch
    /// `container-open`.
    pub(crate) fn open_container(&mut self, player: EntityId, pos: Pos) -> bool {
        let Some(world) = self.members.get(&player) else {
            return false;
        };
        let kind = self.container_at(world, pos).map(|c| c.0);
        if kind.is_none_or(|k| k == Kind::Campfire) {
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
            choice: None,
        });
        self.move_lid(&lid.0, &lid.1, self.viewers(&lid.0, &lid.1), true);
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

    /// Closes the screens of the players who can no longer use a lid that they opened, as
    /// vanilla does each tick: the block is gone or they are too far from it.
    pub(crate) fn shut_lost_lids(&mut self) {
        let lost: Vec<EntityId> = self
            .inventories
            .players
            .iter()
            .filter(|(player, inventory)| {
                inventory.open.as_ref().is_some_and(|open| {
                    let lid = self.chunks.get(&open.world);
                    let counted = lid.is_some_and(|c| c.counts_openers(open.used));
                    counted && !self.still_valid(**player, open)
                })
            })
            .map(|(player, _)| *player)
            .collect();
        for player in lost {
            self.close_screen(player, true);
        }
    }

    /// The block of the open container window `window`.
    pub(crate) fn open_block(&self, player: EntityId, window: i32) -> Option<Pos> {
        let open = self.inventories.players.get(&player)?.open.as_ref()?;
        (open.window == window).then_some(open.used)
    }

    /// Whether the open screen still shows what is there and the player still stands by it.
    pub(super) fn still_valid(&self, player: EntityId, open: &Open) -> bool {
        let same = self.members.get(&player) == Some(&open.world)
            && self
                .container_at(&open.world, open.used)
                .is_some_and(|(kind, at)| kind == open.kind && at == open.at);
        let near = self.parts.positions.get(&player).is_some_and(|p| {
            let [x, y, z] = open.used.map(|v| f64::from(v) + 0.5);
            let (dx, dy, dz) = (p.x - x, p.y + 1.62 - y, p.z - z);
            dx * dx + dy * dy + dz * dz <= REACH * REACH
        });
        same && near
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
            let closed = OpenedContainer {
                window: open.window,
                block: open.used,
            };
            self.raise_screen(player, ClientAction::ContainerClose(closed));
        }
        let had = !left.is_empty();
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

    /// A button of the open screen: a recipe of a stonecutter, or an offer of an
    /// enchanting table.
    pub(crate) fn container_button(&mut self, player: EntityId, window: i32, button: i32) {
        let open = self.inventory(player).open.clone();
        if let Some(open) = open.filter(|o| o.window == window && o.kind == Kind::Enchanting) {
            if self.still_valid(player, &open) {
                self.enchant(player, &open, button);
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
