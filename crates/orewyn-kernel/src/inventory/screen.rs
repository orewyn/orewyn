//! Opening, clicking and closing inventory screens.

use orewyn_model::PlayerCommand;
use orewyn_model::item::{ItemStack, SlotClick};
use orewyn_world::behaviour::Pos;

use super::click::Board;
use super::layout::{self, Open, SlotRef};
use crate::store::EntityId;
use crate::tick::State;

/// The number of the first container window; plugin menus use the numbers below.
const FIRST_WINDOW: i32 = 101;
/// The farthest that a player stays from the middle of an open container.
const REACH: f64 = 8.0;

impl State {
    /// Opens the screen of the block at `pos`, if it has one.
    pub(crate) fn open_container(&mut self, player: EntityId, pos: Pos) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let Some((kind, at)) = self.container_at(&world, pos) else {
            return false;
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
        });
        self.show_window(player);
        true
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

    /// Carries out a click that no plugin cancelled, then shows the true contents.
    pub(crate) fn container_click(&mut self, player: EntityId, click: SlotClick) {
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
        };
        board.click(click, &mut inventory.drag);
        let Board {
            slots,
            cursor,
            spill,
            ..
        } = board;
        inventory.cursor = cursor;
        let changed: Vec<(SlotRef, Option<ItemStack>)> = layout
            .slots
            .iter()
            .zip(before.iter().zip(&slots))
            .filter(|(_, (a, b))| a.stack != b.stack)
            .map(|((at, _), (_, b))| (*at, b.stack.clone()))
            .collect();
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
}
