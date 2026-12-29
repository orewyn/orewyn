//! The counters of the blocks that a player opens.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The counter of using a block, by the block's name without its namespace.
fn counter(block: &str) -> Option<&'static str> {
    if block.ends_with("shulker_box") {
        return Some("open_shulker_box");
    }
    Some(match block {
        "chest" => "open_chest",
        // Every copper chest, whatever its age and wax.
        b if b.ends_with("copper_chest") => "open_chest",
        "trapped_chest" => "trigger_trapped_chest",
        "ender_chest" => "open_enderchest",
        "barrel" => "open_barrel",
        "crafting_table" => "interact_with_crafting_table",
        "furnace" => "interact_with_furnace",
        "blast_furnace" => "interact_with_blast_furnace",
        "smoker" => "interact_with_smoker",
        "campfire" | "soul_campfire" => "interact_with_campfire",
        "hopper" => "inspect_hopper",
        "dispenser" => "inspect_dispenser",
        "dropper" => "inspect_dropper",
        "brewing_stand" => "interact_with_brewingstand",
        "beacon" => "interact_with_beacon",
        "anvil" | "chipped_anvil" | "damaged_anvil" => "interact_with_anvil",
        "grindstone" => "interact_with_grindstone",
        "smithing_table" => "interact_with_smithing_table",
        "loom" => "interact_with_loom",
        "cartography_table" => "interact_with_cartography_table",
        "stonecutter" => "interact_with_stonecutter",
        "lectern" => "interact_with_lectern",
        _ => return None,
    })
}

impl State {
    pub(crate) fn count_use_of_block(&mut self, player: EntityId, pos: [i32; 3]) {
        let block = self.block_name_at(player, pos);
        let block = block.as_deref().and_then(|n| n.strip_prefix("minecraft:"));
        if let Some(key) = block.and_then(counter) {
            self.interacted(player, key);
        }
    }
}
