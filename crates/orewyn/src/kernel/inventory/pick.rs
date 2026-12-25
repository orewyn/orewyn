//! The pick key: the item of the block that a player looks at, selected in the hotbar, fetched
//! from the inventory, or in creative mode added to it, as vanilla does.

use crate::kernel::item_flow::Cause;
use crate::model::item::{ItemStack, MAX_COMPONENT_BYTES};
use crate::model::{GameMode, PlayerCommand};
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::HOTBAR;
use super::give::order;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    pub(crate) fn pick_block(&mut self, player: EntityId, pos: Pos, data: bool) {
        if !self.reaches(player, pos) {
            return;
        }
        let creative = self.game_mode(player) == GameMode::Creative;
        if let Some(item) = self.picked_item(player, pos, creative && data) {
            self.pick_item(player, item, creative);
        }
    }

    /// The item of the block at `pos`, with the block entity's data if `data`.
    fn picked_item(&self, player: EntityId, pos: Pos, data: bool) -> Option<ItemStack> {
        let chunks = self.chunks.get(self.members.get(&player)?)?;
        let state = chunks.state(pos)?;
        let registry = chunks.registry()?;
        let items = &self.inventories.data;
        let block = registry.block_name(state)?;
        let pick = items.picks.get(block)?;
        let info = registry.state(state)?;
        // The one block whose item depends on its state; the report asks the default state.
        let sticky =
            block == "minecraft:piston_head" && info.pairs().any(|p| p == ("type", "sticky"));
        let item = if sticky {
            "minecraft:sticky_piston"
        } else {
            &pick.item
        };
        let mut stack = ItemStack::new(items.table.get(item)?, 1)?;
        // A value that a plain item has is no change, so the two stack.
        let keeps: Vec<(&str, &str)> = info
            .pairs()
            .filter(|(property, value)| {
                let plain = pick.keeps.iter().find(|k| k.0 == *property);
                plain.is_some_and(|k| k.1 != *value)
            })
            .collect();
        let nbt = chunks.block_entity(pos).unwrap_or_default();
        if let Some(format) = &items.format {
            let components = format.picked(&items.table, nbt, &keeps, data);
            // What is too much for a stack is left out, and the plain item is picked.
            if components.len() <= MAX_COMPONENT_BYTES {
                stack.components = components.into();
            }
        }
        Some(stack)
    }

    /// Selects a stack that is the same as `item`: in the hotbar where it is, or fetched into
    /// it. Creative mode adds the item if the player has none. The client is told the held
    /// slot in every case, as vanilla does.
    fn pick_item(&mut self, player: EntityId, item: ItemStack, creative: bool) {
        let own = &self.inventory(player).own;
        let found = order()
            .into_iter()
            .find(|at| own[*at].as_ref().is_some_and(|s| s.same_as(&item)));
        let changed = match found {
            Some(at) if at >= HOTBAR => {
                self.inventory(player).selected = u8::try_from(at - HOTBAR).unwrap_or(0);
                false
            }
            Some(at) => {
                let to = self.slot_to_fill(player);
                self.inventory(player)
                    .own
                    .swap(HOTBAR + usize::from(to), at);
                true
            }
            None if creative => {
                self.player_flow(player, Some(&item.kind.name), Cause::Creative);
                let to = self.slot_to_fill(player);
                let own = &mut self.inventory(player).own;
                let held = HOTBAR + usize::from(to);
                // What the slot held moves to a free one; with none, it is gone.
                if own[held].is_some()
                    && let Some(free) = order().into_iter().find(|at| own[*at].is_none())
                {
                    own.swap(held, free);
                }
                own[held] = Some(item);
                true
            }
            None => false,
        };
        let selected = self.inventory(player).selected;
        self.send_command(player, PlayerCommand::HeldSlot(selected));
        if changed {
            self.show_window(player);
        }
    }

    /// Selects the hotbar slot that an item from elsewhere goes into: the first empty one from
    /// the selected slot on, else the first without an enchanted item, else the selected one.
    fn slot_to_fill(&mut self, player: EntityId) -> u8 {
        let format = self.inventories.data.format.clone();
        let inventory = self.inventory(player);
        let selected = inventory.selected;
        let from_selected = || (0..9).map(|i| (selected + i) % 9);
        let held = |slot: u8| inventory.own[HOTBAR + usize::from(slot)].as_ref();
        let enchanted = |s: &ItemStack| format.as_ref().is_some_and(|f| f.enchanted(&s.components));
        let to = from_selected()
            .find(|s| held(*s).is_none())
            .or_else(|| from_selected().find(|s| !held(*s).is_some_and(enchanted)))
            .unwrap_or(selected);
        inventory.selected = to;
        to
    }
}
