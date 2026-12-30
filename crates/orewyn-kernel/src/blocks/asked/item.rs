//! `orewyn:player/use-item-on-block`: the held item used on a block whose own use took nothing
//! ([ADR-3405](../../../../../docs/adr/ADR-3405-an-item-use-on-a-block-comes-after-the-blocks-own.md)).

use orewyn_shared::world::behaviour::Held;

use super::Intent;
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::BuildAct;
use crate::kernel::events::wire::Datum;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{BlockDeed, ClientAction, UseOnBlock};

pub(in crate::blocks) const ITEM_ON_BLOCK: &str = "orewyn:player/use-item-on-block";

/// A use of an item on a block that waits for plugins.
#[derive(Debug)]
pub(in crate::blocks) struct ItemOnBlock {
    used: UseOnBlock,
    hotbar: u8,
    creative: bool,
    /// The item as it was.
    held: ItemStack,
}

impl ItemOnBlock {
    pub(super) fn used(&self) -> &UseOnBlock {
        &self.used
    }
}

impl State {
    /// Holds the item's use back and raises its event.
    pub(in crate::blocks) fn hold_item_on_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        (hotbar, creative): (u8, bool),
        held: ItemStack,
    ) -> Result<(), String> {
        let act = BuildAct::ItemOnBlock {
            block: used.block,
            face: used.face,
            cursor: used.cursor.map(f32::to_bits),
            item: held.kind.name.clone(),
            block_id: self
                .block_name_at(player, used.block)
                .ok_or("the chunk is not loaded")?,
        };
        let intent = Intent::ItemOnBlock(Box::new(ItemOnBlock {
            used: *used,
            hotbar,
            creative,
            held,
        }));
        // Nothing is known to change, so no other click waits behind this one.
        self.hold_build(player, Vec::new(), act, intent)
    }

    /// Does the use that nothing cancelled. `sequence` is the client's for the click.
    pub(super) fn finish_item_on_block(
        &mut self,
        player: EntityId,
        sequence: i32,
        waiting: ItemOnBlock,
        res: &Resolution,
    ) -> Result<(), String> {
        let ItemOnBlock {
            used,
            hotbar,
            creative,
            held,
        } = waiting;
        let now = self.inventory(player).hotbar(hotbar);
        if now.is_none_or(|s| !s.same_as(&held)) {
            self.refuse_item_on_block(player, &used);
            return Err("the item is gone".to_owned());
        }
        if res.winners.contains_key("cost") {
            return self.take_item_on_block(player, &used, (hotbar, creative), &held, res);
        }
        // A placement that waits in turn acknowledges the click after its own event.
        self.acknowledge(player, sequence);
        let done = self.item_on_block(player, &used, (hotbar, creative), held);
        if done.is_err() {
            self.refuse_item_on_block(player, &used);
        }
        done
    }

    /// A plugin took the use: it counts, and costs what the plugin says.
    fn take_item_on_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        (hotbar, creative): (u8, bool),
        held: &ItemStack,
        res: &Resolution,
    ) -> Result<(), String> {
        // The plugin changes the blocks itself, so the client gets what is there now.
        self.refuse_item_on_block(player, used);
        let field = res.fields.iter().find(|f| f.field == "cost");
        let cost = match field.and_then(|f| f.values.first()) {
            Some(Datum::Str(text)) => cost_of(text),
            _ => None,
        }
        .ok_or("the cost is not one of `keep`, `use-one`, `damage <n>` or `becomes <item>`")?;
        self.swing(player, used.hand);
        self.used(player, &held.kind.name);
        self.block_deed(player, BlockDeed::ItemUsedOn, used.block, Some(held));
        self.block_deed(player, BlockDeed::Used, used.block, Some(held));
        if !creative {
            self.spend_hand(player, used.hand, hotbar, cost);
        }
        Ok(())
    }

    /// Puts the client right about what it predicted of a use that did not happen, and stops
    /// the use of the item that may follow the click.
    pub(super) fn refuse_item_on_block(&mut self, player: EntityId, used: &UseOnBlock) {
        self.actions.refuse_click(player, used.hand);
        self.show_true_blocks(player, &ClientAction::UseOnBlock(*used));
        self.show_window(player);
    }
}

/// The cost as `Decisions::take` of the SDK writes it.
fn cost_of(text: &str) -> Option<Held> {
    Some(match text.split_once(' ') {
        None if text == "keep" => Held::Keep,
        None if text == "use-one" => Held::UseOne,
        Some(("damage", by)) => Held::Damage(by.parse().ok()?),
        Some(("becomes", item)) => Held::Becomes(item.to_owned()),
        _ => return None,
    })
}
