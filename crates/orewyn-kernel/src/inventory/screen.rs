//! Opening, clicking and closing inventory screens.

use orewyn_model::item::{ItemStack, SlotClick};
use orewyn_model::{ClientAction, OpenedContainer, PlayerCommand};
use orewyn_world::behaviour::Pos;

use super::allowed::{Allowed, Ask};
use super::click::{Board, Drag};
use super::container::Kind;
use super::layout::{self, Open, SlotRef};
use crate::store::EntityId;
use crate::tick::State;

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
        self.show_window(player);
    }

    /// The block of the open container window `window`.
    pub(crate) fn open_block(&self, player: EntityId, window: i32) -> Option<Pos> {
        let open = self.inventories.players.get(&player)?.open.as_ref()?;
        (open.window == window).then_some(open.used)
    }

    /// Whether the open screen still shows what is there and the player still stands by it.
    fn still_valid(&self, player: EntityId, open: &Open) -> bool {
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
        inventory.drag = super::click::Drag::default();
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
            let closed = OpenedContainer {
                window: open.window,
                block: open.used,
            };
            self.raise_screen(player, ClientAction::ContainerClose(closed));
        }
        let had = !left.is_empty();
        for stack in left {
            self.store_or_delete(player, stack);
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
            if let Some(inventory) = self.inventories.players.get_mut(&entity) {
                inventory.open = None;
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

    /// A button of the open screen: a recipe of a stonecutter.
    pub(crate) fn container_button(&mut self, player: EntityId, window: i32, button: i32) {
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
            ClientAction::ContainerCraft(craft) => {
                self.click_screen(player, craft.click, &Allowed::Craft(craft));
            }
            ClientAction::ContainerDrag(drag) => {
                self.click_screen(player, drag.click, &Allowed::Drag(&drag.slots));
            }
            _ => {}
        }
    }

    /// Carries out a click of a client, then shows the true contents.
    pub(crate) fn container_click(&mut self, player: EntityId, click: SlotClick) {
        self.click_screen(player, click, &Allowed::Nothing);
    }

    /// The same, with what plugins already allowed. A click that crafts or ends a drag waits
    /// for the plugins that watch it, and changes nothing until then.
    fn click_screen(&mut self, player: EntityId, click: SlotClick, allowed: &Allowed<'_>) {
        let open = self.inventory(player).open.clone();
        if click.window != open.as_ref().map_or(0, |o| o.window) {
            return self.show_window(player);
        }
        if let Some(open) = &open
            && !self.still_valid(player, open)
        {
            return self.close_screen(player, true);
        }
        let layout = layout::of(open.as_ref());
        let before = self.assemble(player, open.as_ref(), &layout);
        let creative = self.game_mode(player) == orewyn_model::GameMode::Creative;
        let data = std::sync::Arc::clone(&self.inventories.data);
        let visible = layout.visible;
        let targets = |from: usize, stack: &ItemStack| {
            layout::targets(open.as_ref(), visible, &data.recipes, from, stack)
        };
        let inventory = self.inventory(player);
        if let Allowed::Drag(slots) = allowed {
            let over = slots.iter().filter_map(|s| usize::try_from(*s).ok());
            inventory.drag = Drag::over(click.button >> 2, over.collect());
        }
        let cursor = inventory.cursor.clone();
        let mut board = Board {
            slots: before.clone(),
            cursor: inventory.cursor.take(),
            hotbar: layout.hotbar,
            off_hand: layout.off_hand,
            grid: layout.grid.clone(),
            targets: &targets,
            creative,
            recipes: &data.recipes,
            items: &data.table,
            spill: Vec::new(),
            made: None,
            taken: None,
            dragged: Vec::new(),
        };
        board.click(click, &mut inventory.drag);
        if let Some(ask) = allowed.ask(click, &board) {
            match ask {
                Ask::Plugins(action) if !self.raise_screen(player, action.clone()) => {}
                Ask::Plugins(_) => {
                    self.inventory(player).cursor = cursor;
                    return;
                }
                Ask::Refuse => {
                    self.inventory(player).cursor = cursor;
                    return self.show_window(player);
                }
            }
        }
        let Board {
            slots,
            cursor,
            spill,
            ..
        } = board;
        self.inventory(player).cursor = cursor;
        let changed: Vec<(SlotRef, Option<ItemStack>)> = layout
            .slots
            .iter()
            .zip(before.iter().zip(&slots))
            .filter(|(_, (a, b))| a.stack != b.stack)
            .map(|((at, _), (_, b))| (*at, b.stack.clone()))
            .collect();
        self.forget_choice(player, &changed);
        let blocks = self.write_back(player, open.as_ref(), changed);
        for stack in spill {
            self.store_or_delete(player, stack);
        }
        self.show_window(player);
        for pos in blocks {
            if let Some(open) = &open {
                self.show_viewers(&open.world, pos, Some(player));
            }
        }
    }

    /// Another item in a stonecutter loses the chosen recipe, as in vanilla.
    fn forget_choice(&mut self, player: EntityId, changed: &[(SlotRef, Option<ItemStack>)]) {
        let inventory = self.inventory(player);
        let old = inventory
            .table
            .get(1)
            .and_then(Option::as_ref)
            .map(|s| s.kind.id);
        let new = changed.iter().find(|c| c.0 == SlotRef::Table(1));
        if let Some(open) = &mut inventory.open
            && open.kind == Kind::Stonecutter
            && new.is_some_and(|c| c.1.as_ref().map(|s| s.kind.id) != old)
        {
            open.choice = None;
        }
    }
}
