//! One click on the open screen: the board it changes and what is written back.

use crate::model::GameMode;
use crate::model::item::{ItemStack, Maps, NewMap, SlotClick};
use orewyn_shared::world::behaviour::Pos;

use super::WORN;
use super::allowed::{Allowed, Ask};
use super::click::{Anvil, Board, Bundles, Drag, Slot};
use super::container::Kind;
use super::layout::{self, Layout, Open, SlotRef};
use crate::kernel::item_events::{DROP, DropFrom};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Carries out a click of a client, then shows the true contents.
    pub(crate) fn container_click(&mut self, player: EntityId, click: SlotClick) {
        self.click_screen(player, click, &Allowed::Nothing);
    }

    /// Runs a click again whose drop the plugins allowed.
    pub(crate) fn click_allowed_drop(
        &mut self,
        player: EntityId,
        click: SlotClick,
        item: &str,
        count: u8,
    ) {
        self.click_screen(player, click, &Allowed::Drop { item, count });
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
        // The book of a lectern leaves only by its button.
        let shut = open.as_ref().is_some_and(|o| o.kind == Kind::Lectern);
        if shut || click.window != open.as_ref().map_or(0, |o| o.window) {
            return self.show_window(player);
        }
        if let Some(open) = &open
            && !self.still_valid(player, open)
        {
            return self.close_screen(player, true);
        }
        let mode = self.game_mode(player);
        if mode == GameMode::Spectator {
            return self.look_only(player, click);
        }
        let layout = layout::of(open.as_ref());
        let before = self.assemble(player, open.as_ref(), &layout);
        let creative = mode == GameMode::Creative;
        let data = std::sync::Arc::clone(&self.inventories.data);
        let maps = self.working_maps().cloned();
        let visible = layout.visible;
        let targets = |from: usize, stack: &ItemStack| {
            layout::targets(open.as_ref(), visible, &data.recipes, from, stack)
        };
        let unlocked = self.unlocked_only(player);
        let anvil = self.anvil_forge(player, open.as_ref());
        let smithed = self.claimed_smithing(player, open.as_ref());
        let trade = self.trading(player, open.as_ref());
        let inventory = self.inventory(player);
        // A click resends the screen, which makes the client forget its pick.
        let picked = inventory.picked.take();
        let format = data.format.as_deref();
        resume_drag(&mut inventory.drag, click, allowed);
        let cursor = inventory.cursor.clone();
        let mut board = Board {
            slots: before.clone(),
            cursor: inventory.cursor.take(),
            hotbar: layout.hotbar,
            off_hand: layout.off_hand,
            grid: layout.grid.clone(),
            anvil: anvil.as_ref().map(|(f, level)| Anvil::new(f, *level)),
            smithed,
            trade,
            targets: &targets,
            creative,
            recipes: &data.recipes,
            items: &data.table,
            bundles: format.map(|format| Bundles { format, picked }),
            maps: maps.as_deref().map(|m| -> &dyn Maps { m }),
            unlocked,
            charted: Vec::new(),
            spill: Vec::new(),
            thrown: Vec::new(),
            made: None,
            taken: None,
            crafted: 0,
            dragged: Vec::new(),
        };
        board.click(click, &mut inventory.drag);
        if !creative && open.is_none() && self.takes_off_bound(&before, &board.slots) {
            self.inventory(player).cursor = cursor;
            return self.show_window(player);
        }
        if let Some(refused) = self.held_back(player, click, allowed, &board) {
            self.inventory(player).cursor = cursor;
            if refused {
                self.show_window(player);
            }
            return;
        }
        if !save_maps(maps.as_deref().map(|m| -> &dyn Maps { m }), &board.charted) {
            self.inventory(player).cursor = cursor;
            return self.show_window(player);
        }
        self.commit_click(player, open.as_ref(), &layout, &before, board);
        self.menu_clicked(player, click);
    }

    /// A spectator moves no item, as with the drop key. A menu of a plugin still hears
    /// the click.
    fn look_only(&mut self, player: EntityId, click: SlotClick) {
        self.menu_clicked(player, click);
        self.show_window(player);
    }

    /// What a click that counts gives the player and costs it.
    fn commit_click(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
        layout: &Layout,
        before: &[Slot],
        board: Board<'_>,
    ) {
        self.count_crafted(player, board.taken.as_ref(), board.crafted);
        self.crafted_flow(player, board.taken.as_ref(), layout.grid.as_ref(), before);
        let paid = board.anvil.as_ref().and_then(Anvil::payment);
        let Board {
            slots,
            cursor,
            spill,
            thrown,
            taken,
            trade,
            ..
        } = board;
        self.inventory(player).cursor = cursor;
        self.took(player, open, taken.as_ref(), layout, before);
        self.apply_slots(player, open, layout, before, &slots, (spill, thrown));
        self.anvil_used(player, open, paid);
        if let (Some(Kind::Merchant(villager)), Some(trade)) = (open.map(|o| o.kind), trade) {
            if !self.shop_traded(player, &trade.offers, &trade.done) {
                self.traded(player, villager, trade.offers, &trade.done);
            }
            self.show_window(player);
        }
    }

    /// Whether a click on the own window takes off armour with the curse of binding.
    fn takes_off_bound(&self, before: &[Slot], after: &[Slot]) -> bool {
        let slots = before.iter().zip(after);
        slots.skip(WORN.start).take(WORN.len()).any(|(was, is)| {
            was.stack != is.stack && was.stack.as_ref().is_some_and(|s| self.binds(s))
        })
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
        self.after_click(player, open, blocks);
    }

    /// `None` if the click counts now. A craft or a drag may wait for the plugins
    /// (`false`) or be refused (`true`), and the client is shown the screen again.
    fn held_back(
        &mut self,
        player: EntityId,
        click: SlotClick,
        allowed: &Allowed<'_>,
        board: &Board<'_>,
    ) -> Option<bool> {
        match allowed.ask(click, board)? {
            Ask::Plugins(action) => self.raise_screen(player, action).then_some(false),
            Ask::Drop(item, count) if self.watched(DROP) => {
                self.hold_drop(player, &item, count, DropFrom::Click(click));
                Some(false)
            }
            Ask::Drop(..) => None,
            Ask::Refuse => Some(true),
        }
    }

    /// Shows the containers that a click changed to their other viewers.
    fn after_click(&mut self, player: EntityId, open: Option<&Open>, blocks: Vec<Pos>) {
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
            self.count_drop(player, &stack);
            self.throw_item(player, stack);
        }
    }
}

/// Takes up again the drag that plugins were asked about.
fn resume_drag(drag: &mut Drag, click: SlotClick, allowed: &Allowed<'_>) {
    if let Allowed::Drag(slots) = allowed {
        let over = slots.iter().filter_map(|s| usize::try_from(*s).ok());
        *drag = Drag::over(click.button >> 2, over.collect());
    }
}

/// Saves the new maps of a click, before an item names one. `false` if that failed.
fn save_maps(maps: Option<&dyn Maps>, new: &[NewMap]) -> bool {
    let Some(maps) = maps.filter(|_| !new.is_empty()) else {
        return true;
    };
    maps.save(new)
        .inspect_err(|e| tracing::error!(exception.message = %e, "a map was not saved"))
        .is_ok()
}
