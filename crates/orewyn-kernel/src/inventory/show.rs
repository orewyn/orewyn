//! Sending a client the screen it has open, and the other viewers of a block theirs.

use crate::model::PlayerCommand;
use crate::model::item::Maps;
use crate::model::item::{BeaconData, Ingredient, ItemStack, Stonecutter, Window};
use orewyn_shared::world::behaviour::Pos;

use super::click::{Anvil, Board};
use super::container::Kind;
use super::layout::{self, Open};
use super::mount::mount_window;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;

impl State {
    /// Shows the other players who look into the block at `pos` what it holds now.
    pub(crate) fn show_viewers(&mut self, world: &str, pos: Pos, except: Option<EntityId>) {
        let viewers: Vec<EntityId> = self
            .inventories
            .players
            .iter()
            .filter(|(player, i)| {
                Some(**player) != except
                    && i.open
                        .as_ref()
                        .is_some_and(|o| o.world == world && o.at.contains(&pos))
            })
            .map(|(player, _)| *player)
            .collect();
        for viewer in viewers {
            self.show_window(viewer);
        }
    }

    /// The powers of an open beacon and the page of an open lectern.
    fn lectern_and_beacon(&self, open: Option<&Open>) -> (Option<BeaconData>, Option<i16>) {
        let beacon = open.filter(|o| o.kind == Kind::Beacon).map(|o| {
            self.read_container(&o.world, o.used)
                .beacon
                .unwrap_or_default()
        });
        let page = open.filter(|o| o.kind == Kind::Lectern).map(|o| {
            let page = self.read_container(&o.world, o.used).page;
            i16::try_from(page).unwrap_or(i16::MAX)
        });
        (beacon, page)
    }

    /// What a client lets into the slots of an open smithing table: what the recipes name,
    /// or any item where a plugin says what is made.
    fn smithing_sets(&self, open: Option<&Open>) -> Option<[Ingredient; 3]> {
        let open = open.filter(|o| o.kind == Kind::Smithing)?;
        let data = &self.inventories.data;
        if self.works(open, BlockHook::Smith).is_none() {
            return Some(data.recipes.smithing_sets());
        }
        let all: Ingredient = data.table.ids().collect();
        Some([all.clone(), all.clone(), all])
    }

    /// Sends the client the screen it has open, or its inventory, as the instance has it.
    pub(crate) fn show_window(&mut self, player: EntityId) {
        let open = self.inventory(player).open.clone();
        let layout = layout::of(open.as_ref());
        let enchanting = self.enchanting_screen(player, open.as_ref());
        let mut slots = self.assemble(player, open.as_ref(), &layout);
        let data = std::sync::Arc::clone(&self.inventories.data);
        let targets = |_: usize, _: &ItemStack| Vec::new();
        let unlocked = self.unlocked_only(player);
        let anvil = self.anvil_forge(player, open.as_ref());
        let claimed = self.claimed_answers(player, open.as_ref(), layout.grid.as_ref(), &slots);
        let trade = self.trading(player, open.as_ref());
        let crafter = open.as_ref().and_then(|o| self.crafter_screen(o));
        let mut board = Board {
            slots: std::mem::take(&mut slots),
            cursor: None,
            hotbar: layout.hotbar,
            off_hand: layout.off_hand,
            grid: layout.grid.clone(),
            anvil: anvil.as_ref().map(|(f, level)| Anvil::new(f, *level)),
            claimed,
            trade,
            targets: &targets,
            creative: false,
            recipes: &data.recipes,
            items: &data.table,
            bundles: None,
            maps: self.inventories.maps.as_deref().map(|m| -> &dyn Maps { m }),
            unlocked,
            charted: Vec::new(),
            spill: Vec::new(),
            thrown: Vec::new(),
            made: None,
            taken: None,
            crafted: 0,
            dragged: Vec::new(),
        };
        board.refresh();
        let repair_cost = board.anvil.as_ref().map(|a| a.forged.cost);
        let (menu, title, plugin_menu) = self.heading(player, open.as_ref());
        let merchant = self.merchant_screen(player, open.as_ref());
        let timers = open.as_ref().and_then(|o| self.screen_timers(o));
        let stonecutter = open
            .as_ref()
            .filter(|o| o.kind == Kind::Stonecutter)
            .map(|o| Stonecutter {
                recipes: std::sync::Arc::clone(&data.recipes.cutting),
                selected: o.choice,
            });
        let smithing = self.smithing_sets(open.as_ref());
        let (beacon, page) = self.lectern_and_beacon(open.as_ref());
        let loom = open.as_ref().filter(|o| o.kind == Kind::Loom);
        let loom = loom.map(|o| self.marked_pattern(player, o));
        let mut slots: Vec<_> = board.slots.into_iter().map(|s| s.stack).collect();
        slots.truncate(layout.visible);
        self.show_locked(player, &mut slots);
        let window = Window {
            id: open.as_ref().map_or(0, |o| o.window),
            menu,
            title,
            slots,
            cursor: self.inventory(player).cursor.clone(),
            timers,
            stonecutter,
            crafter,
            enchanting,
            smithing,
            beacon,
            page,
            loom,
            repair_cost,
            plugin_menu,
            merchant,
            mount: open.as_ref().and_then(mount_window),
        };
        self.send_command(player, PlayerCommand::Window(Box::new(window)));
        self.publish_inventory(player);
    }
}
