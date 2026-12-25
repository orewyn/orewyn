//! The slots of a screen: read from where they are kept, written back and shown.

use crate::model::PlayerCommand;
use crate::model::item::{ContainerData, ItemStack, Stonecutter, Window};
use orewyn_shared::world::behaviour::Pos;

use super::click::{Anvil, Board, Rule, Slot};
use super::container::Kind;
use super::layout::{self, Layout, Open, SlotRef};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The changed slots of one block.
type Changes = Vec<(usize, Option<ItemStack>)>;

impl State {
    fn read_slot(&self, player: EntityId, at: SlotRef) -> Option<ItemStack> {
        let inventory = self.inventories.players.get(&player)?;
        let slot = |list: &[Option<ItemStack>], i: usize| list.get(i).cloned().flatten();
        match at {
            SlotRef::Own(i) => slot(&inventory.own, i),
            SlotRef::Ender(i) => slot(&inventory.ender, i),
            SlotRef::Table(i) => slot(&inventory.table, i),
            SlotRef::Menu(i) => slot(&inventory.menu.as_ref()?.slots, i),
            SlotRef::Cart(i) => {
                let open = inventory.open.as_ref()?;
                slot(&self.cart_slots(open), i)
            }
            SlotRef::Block(pos, i) => {
                let world = &inventory.open.as_ref()?.world;
                let data = self.read_container(world, pos);
                data.items
                    .into_iter()
                    .find(|s| usize::from(s.0) == i)
                    .map(|s| s.1)
            }
        }
    }

    /// The stacks of a screen with their rules, each block entity read once.
    pub(super) fn assemble(
        &self,
        player: EntityId,
        open: Option<&Open>,
        layout: &Layout,
    ) -> Vec<Slot> {
        let mut blocks: Vec<(Pos, Vec<Option<ItemStack>>)> = Vec::new();
        if let Some(open) = open
            && let Some((_, size)) = open.kind.entity()
        {
            for &pos in &open.at {
                blocks.push((pos, self.container_slots(&open.world, pos, size)));
            }
        }
        let disabled = open.map_or(0, |o| self.disabled_slots(o));
        // Read once, as the blocks are.
        let cart = open.map_or_else(Vec::new, |o| self.cart_slots(o));
        layout
            .slots
            .iter()
            .map(|&(at, mut rule)| {
                // A disabled slot of a crafter takes nothing.
                // Only a crafter has any, and its slots are numbered below 16.
                if matches!(at, SlotRef::Block(_, i) if i < 16 && disabled & 1 << i != 0) {
                    rule = Rule::Output;
                }
                let stack = match at {
                    SlotRef::Block(pos, i) => blocks
                        .iter()
                        .find(|b| b.0 == pos)
                        .and_then(|b| b.1.get(i).cloned().flatten()),
                    SlotRef::Cart(i) => cart.get(i).cloned().flatten(),
                    at => self.read_slot(player, at),
                };
                Slot { stack, rule }
            })
            .collect()
    }

    /// Writes changed slots where they are kept. Returns the blocks whose contents changed.
    pub(super) fn write_back(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
        changed: Vec<(SlotRef, Option<ItemStack>)>,
    ) -> Vec<Pos> {
        let mut blocks: Vec<(Pos, Changes)> = Vec::new();
        let mut cart: Changes = Vec::new();
        let inventory = self.inventory(player);
        for (at, stack) in changed {
            let slot = match at {
                SlotRef::Cart(i) => {
                    cart.push((i, stack));
                    continue;
                }
                SlotRef::Own(i) => inventory.own.get_mut(i),
                SlotRef::Ender(i) => inventory.ender.get_mut(i),
                SlotRef::Table(i) => inventory.table.get_mut(i),
                SlotRef::Menu(i) => inventory.menu.as_mut().and_then(|m| m.slots.get_mut(i)),
                SlotRef::Block(pos, i) => {
                    if let Some(b) = blocks.iter_mut().find(|b| b.0 == pos) {
                        b.1.push((i, stack));
                    } else {
                        blocks.push((pos, vec![(i, stack)]));
                    }
                    continue;
                }
            };
            if let Some(slot) = slot {
                *slot = stack;
            }
        }
        let Some(open) = open else {
            return Vec::new();
        };
        self.set_cart_slots(player, open, &cart);
        for (pos, changes) in &blocks {
            let mut data = self.read_container(&open.world, *pos);
            if matches!(open.kind, Kind::Furnace(_)) {
                self.pay_if_taken(player, *pos, &mut data, changes);
            }
            if open.kind == Kind::Brewing {
                self.brewed_deeds(player, &data, changes);
            }
            self.set_container_slots(&open.world, *pos, open.kind, data, changes);
        }
        blocks.into_iter().map(|b| b.0).collect()
    }

    /// Puts changed slots of one block into what it held, and keeps that.
    pub(super) fn set_container_slots(
        &mut self,
        world: &str,
        pos: Pos,
        kind: Kind,
        mut data: ContainerData,
        changes: &[(usize, Option<ItemStack>)],
    ) {
        for (i, stack) in changes {
            data.items.retain(|s| usize::from(s.0) != *i);
            if let (Ok(i), Some(stack)) = (u8::try_from(*i), stack) {
                data.items.push((i, stack.clone()));
            }
        }
        data.items.sort_by_key(|s| s.0);
        self.put_contents(world, pos, kind, &data);
    }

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

    /// Sends the client the screen it has open, or its inventory, as the instance has it.
    pub(crate) fn show_window(&mut self, player: EntityId) {
        let open = self.inventory(player).open.clone();
        let layout = layout::of(open.as_ref());
        let enchanting = self.enchanting_screen(player, open.as_ref());
        let mut slots = self.assemble(player, open.as_ref(), &layout);
        let data = std::sync::Arc::clone(&self.inventories.data);
        let targets = |_: usize, _: &ItemStack| Vec::new();
        let unlocked = self.unlocked_only(player);
        let forge = self.anvil_forge(player, open.as_ref());
        let level = self.inventory(player).experience.level;
        let mut board = Board {
            slots: std::mem::take(&mut slots),
            cursor: None,
            hotbar: layout.hotbar,
            off_hand: layout.off_hand,
            grid: layout.grid.clone(),
            anvil: forge.as_deref().map(|f| Anvil::new(f, level)),
            targets: &targets,
            creative: false,
            recipes: &data.recipes,
            items: &data.table,
            maps: self.inventories.maps.as_deref(),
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
        let timers = open.as_ref().and_then(|o| self.screen_timers(o));
        let stonecutter = open
            .as_ref()
            .filter(|o| o.kind == Kind::Stonecutter)
            .map(|o| Stonecutter {
                recipes: std::sync::Arc::clone(&data.recipes.cutting),
                selected: o.choice,
            });
        let smithing = open
            .as_ref()
            .filter(|o| o.kind == Kind::Smithing)
            .map(|_| data.recipes.smithing_sets());
        let crafter = open.as_ref().and_then(|o| self.crafter_screen(o));
        let beacon = open.as_ref().filter(|o| o.kind == Kind::Beacon).map(|o| {
            self.read_container(&o.world, o.used)
                .beacon
                .unwrap_or_default()
        });
        let page = open.as_ref().filter(|o| o.kind == Kind::Lectern).map(|o| {
            let page = self.read_container(&o.world, o.used).page;
            i16::try_from(page).unwrap_or(i16::MAX)
        });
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
        };
        self.send_command(player, PlayerCommand::Window(Box::new(window)));
        self.publish_inventory(player);
    }
}
