//! The debug stick, as vanilla's: for a creative operator a left click selects a property of the
//! clicked block and a right click cycles its value, backwards while sneaking. It breaks no
//! block and places nothing.

use std::sync::Arc;

use crate::model::item::ItemStack;
use crate::model::{BlockDeed, Dig, DigStage, Hand, Message, PlayerCommand, UseOnBlock};
use orewyn_shared::world::behaviour::{BlockView, ItemEdit, Pos};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

const STICK: &str = "minecraft:debug_stick";

/// The hand that holds the stick, and its hotbar slot.
type Held = (Hand, u8);

impl State {
    /// Whether the main hand holds a debug stick.
    pub(super) fn holds_debug_stick(&self, player: EntityId) -> bool {
        let held = self.inventories.players.get(&player).and_then(|i| i.held());
        held.is_some_and(|h| h.kind.name == STICK)
    }

    /// A left click with the stick. It selects a property, and never breaks the block.
    pub(super) fn dig_with_debug_stick(
        &mut self,
        player: EntityId,
        dig: &Dig,
        creative: bool,
    ) -> Result<(), String> {
        // The client of a creative player only starts.
        if creative && dig.stage != DigStage::Start {
            return Ok(());
        }
        if creative && self.is_game_master_player(player) {
            let selected = self.inventory(player).selected;
            self.use_debug_stick(player, dig.block, (Hand::Main, selected), false);
            // The client has broken nothing, so there is nothing to put back.
            return Ok(());
        }
        Err("a debug stick breaks no block".to_owned())
    }

    /// A right click on a block. Returns whether the item is a debug stick.
    pub(super) fn click_with_debug_stick(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: &ItemStack,
    ) -> bool {
        if held.kind.name != STICK {
            return false;
        }
        if self.is_game_master_player(player)
            && self.use_debug_stick(player, used.block, (used.hand, hotbar), true)
        {
            self.swing(player, used.hand);
            self.used(player, STICK);
            self.block_deed(player, BlockDeed::ItemUsedOn, used.block, Some(held));
        }
        true
    }

    /// Selects the next property of the block at `pos`, or with `cycle` changes the value of
    /// the selected one. Returns whether the block has properties.
    fn use_debug_stick(
        &mut self,
        player: EntityId,
        pos: Pos,
        (hand, hotbar): Held,
        cycle: bool,
    ) -> bool {
        let backwards = self.body(player).stance.sneaking;
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let Some(chunks) = self.chunks.get(&world) else {
            return false;
        };
        let Some((registry, state)) = chunks.registry().zip(chunks.state(pos)) else {
            return false;
        };
        let (Some(block), Some(info)) = (registry.block_name(state), registry.state(state)) else {
            return false;
        };
        let block = block.to_owned();
        let pairs: Vec<(String, String)> = info
            .pairs()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        if pairs.is_empty() {
            self.say_debug(player, "empty", vec![block]);
            return false;
        }
        let inventory = self.inventory(player);
        let stack = match hand {
            Hand::Main => inventory.hotbar(hotbar).cloned(),
            Hand::Off => inventory
                .own
                .get(crate::kernel::inventory::OFF_HAND)
                .cloned()
                .flatten(),
        };
        let format = self.inventories.data.format.clone();
        let chosen = format
            .as_ref()
            .zip(stack.as_ref())
            .and_then(|(f, s)| f.debug_property(&s.components, &block));
        let at = chosen.and_then(|name| pairs.iter().position(|p| p.0 == name));
        if cycle {
            let (property, _) = &pairs[at.unwrap_or(0)];
            let registry = self.chunks.get(&world).and_then(|c| c.registry());
            let Some((next, value)) = registry.and_then(|r| {
                let next = r.cycled(state, property, backwards)?;
                let value = r.state(next)?.pairs().find(|p| p.0 == property)?.1;
                Some((next, value.to_owned()))
            }) else {
                return false;
            };
            self.put_state(&world, pos, next);
            self.say_debug(player, "update", vec![property.clone(), value]);
            return true;
        }
        // Without a choice, forwards starts at the first property and backwards at the last.
        let len = pairs.len();
        let next = match (at, backwards) {
            (Some(at), false) => (at + 1) % len,
            (Some(at), true) => (at + len - 1) % len,
            (None, false) => 0,
            (None, true) => len - 1,
        };
        let (property, value) = pairs[next].clone();
        if let Some((format, mut stack)) = format.zip(stack) {
            let edit = ItemEdit::DebugProperty {
                block,
                property: property.clone(),
            };
            stack.components = Arc::from(format.edited(&stack.components, &edit));
            self.inventory(player).set_held(hand, hotbar, Some(stack));
            self.show_window(player);
        }
        self.say_debug(player, "select", vec![property, value]);
        true
    }

    /// Writes a message of the stick above the hotbar.
    fn say_debug(&mut self, player: EntityId, what: &str, params: Vec<String>) {
        let message = Message {
            translatable_params: params,
            ..Message::key(&format!("item.minecraft.debug_stick.{what}"))
        };
        let command = PlayerCommand::SystemMessage {
            message,
            overlay: true,
        };
        self.send_command(player, command);
    }
}
