//! One click on the open screen: the board it changes and what is written back.

use crate::model::item::{ItemStack, SlotClick};

use super::allowed::{Allowed, Ask};
use super::click::{Board, Drag, Make, Slot};
use super::container::Kind;
use super::layout::{self, Layout, Open, SlotRef};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Carries out a click of a client, then shows the true contents.
    pub(crate) fn container_click(&mut self, player: EntityId, click: SlotClick) {
        self.click_screen(player, click, &Allowed::Nothing);
    }

    /// The same, with what plugins already allowed. A click that crafts or ends a drag waits
    /// for the plugins that watch it, and changes nothing until then.
    pub(super) fn click_screen(
        &mut self,
        player: EntityId,
        click: SlotClick,
        allowed: &Allowed<'_>,
    ) {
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
        let creative = self.game_mode(player) == crate::model::GameMode::Creative;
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
            thrown: Vec::new(),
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
            thrown,
            taken,
            ..
        } = board;
        self.inventory(player).cursor = cursor;
        if let (Some(made), Some(grid)) = (taken, &layout.grid)
            && let Make::Craft(_) = grid.make
        {
            let inputs = before.iter().skip(grid.first).take(grid.make.inputs());
            let items: Vec<i32> = inputs
                .filter_map(|s| Some(s.stack.as_ref()?.kind.id))
                .collect();
            self.award_crafted(player, made.kind.id, &items);
        }
        self.apply_slots(
            player,
            open.as_ref(),
            &layout,
            &before,
            &slots,
            (spill, thrown),
        );
    }

    /// Writes back the slots that differ, gives back what has no slot and what is thrown,
    /// and shows it all to whoever looks.
    pub(super) fn apply_slots(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
        layout: &Layout,
        before: &[Slot],
        slots: &[Slot],
        (spill, thrown): (Vec<ItemStack>, Vec<ItemStack>),
    ) {
        let changed: Vec<(SlotRef, Option<ItemStack>)> = layout
            .slots
            .iter()
            .zip(before.iter().zip(slots))
            .filter(|(_, (a, b))| a.stack != b.stack)
            .map(|((at, _), (_, b))| (*at, b.stack.clone()))
            .collect();
        self.forget_choice(player, &changed);
        let blocks = self.write_back(player, open, changed);
        self.give_back(player, spill, thrown);
        self.show_window(player);
        for pos in blocks {
            if let Some(open) = open {
                // Plugins that react to the click read what it left.
                self.publish_container(&open.world, pos);
                self.show_viewers(&open.world, pos, Some(player));
            }
        }
    }

    /// What a click left without a slot goes to the inventory, and what it threw, into the
    /// world.
    fn give_back(&mut self, player: EntityId, spill: Vec<ItemStack>, thrown: Vec<ItemStack>) {
        for stack in spill {
            self.store_or_drop(player, stack);
        }
        for stack in thrown {
            self.throw_item(player, stack);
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
