//! What a click on a block gives the player, and what drops from the block: a full composter, a
//! flower pot.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

impl State {
    /// What a click gives besides the changed blocks: drops.
    pub(super) fn hand_out(
        &mut self,
        player: EntityId,
        spills: Vec<(Pos, String)>,
        gives: Vec<String>,
    ) {
        self.spill(player, spills);
        self.give(player, gives);
    }

    /// Puts one of each item into the player's inventory.
    fn give(&mut self, player: EntityId, gives: Vec<String>) {
        let named = !gives.is_empty();
        for name in gives {
            let kind = self.inventories.data.table.get(&name);
            if let Some(stack) = kind.and_then(|kind| ItemStack::new(kind, 1)) {
                self.made_flow(&stack, crate::kernel::item_flow::Cause::Crafted);
                self.store_or_drop(player, stack);
            }
        }
        if named {
            self.show_window(player);
        }
    }

    /// Drops one of each item above its position, in the player's world.
    fn spill(&mut self, player: EntityId, spills: Vec<(Pos, String)>) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        for ([x, y, z], name) in spills {
            let stack = self.inventories.data.table.get(&name);
            if let Some(stack) = stack.and_then(|kind| ItemStack::new(kind, 1)) {
                self.made_flow(&stack, crate::kernel::item_flow::Cause::Loot);
                self.drop_from_block(&world, [x, y + 1, z], stack);
            }
        }
    }
}
